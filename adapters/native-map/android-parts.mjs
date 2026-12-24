// Attributes of Android views, drawables, fonts and themes that change another part of the
// view, or that need the level of a drawable, the size of a picture or the files of a font.
//
// Facts: https://developer.android.com/reference/android/R.attr, and the classes in
// https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main (Apache-2.0):
// ClipDrawable, ScaleDrawable, StateListDrawable, FastScroller, ListView, ActionBar.
import { Missing } from "./missing-fact.mjs";
import { colorValue, insetClip, lengthValue, modelFact, plainNumber } from "./model-facts.mjs";
import { sixDecimals } from "./rounding.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const FULL_LEVEL = 10000;
const flagsOf = (value) => String(value ?? "").split("|").map((flag) => flag.trim());
const isLink = (value) => value !== null && typeof value === "object" && typeof value.api === "string" && value.api.startsWith("R.attr.");
const sizeOf = (value, what) => ({ width: numberOf(value?.width, `the width of ${what}`), height: numberOf(value?.height, `the height of ${what}`) });

/** Where a gravity puts a box of one length in another. Without a word for the axis: `usual`. */
function startOf(gravity, axis, room, own, usual) {
  const words = axis === "x" ? { near: ["left", "start"], middle: "center_horizontal", far: ["right", "end"] } : { near: ["top"], middle: "center_vertical", far: ["bottom"] };
  const has = (word) => gravity.includes(word);
  if (words.near.some(has)) return 0;
  if (words.far.some(has)) return room - own;
  return has(words.middle) || has("center") ? (room - own) / 2 : usual(room, own);
}
const boxIn = (gravity, bounds, own) => {
  const middle = (room, length) => (room - length) / 2;
  const [left, top] = [startOf(gravity, "x", bounds.width, own.width, middle), startOf(gravity, "y", bounds.height, own.height, middle)];
  return { left, top, right: left + own.width, bottom: top + own.height };
};

export const androidPartRules = {
  /** The colors and sizes of a theme for one part, in place of the attributes that name them. */
  themed({ rule, read, around }) {
    const theme = around(`R.style.${String(read.at(-1).value).replace(/^.*\//, "")}`, "the values of the theme");
    const pick = (node) => {
      if (Array.isArray(node)) return node.map(pick);
      if (isLink(node)) return Object.hasOwn(theme, node.api.slice(7)) ? theme[node.api.slice(7)] : node;
      return node !== null && typeof node === "object" ? Object.fromEntries(Object.entries(node).map(([name, item]) => [name, pick(item)])) : node;
    };
    const isInside = ({ on }) => !rule.on || on === rule.on || on?.startsWith(`${rule.on}/`);
    return { change: (fact) => (isInside(fact) ? { ...fact, value: pick(fact.value) } : fact) };
  },

  /** An image view as wide or as high as its picture at the other length. */
  ratioOfPicture({ rule, given, around, like }) {
    if (given("adjustViewBounds") !== true) return {};
    const { width, height } = sizeOf(around(rule.picture, "the size of the picture"), "the picture");
    return { gives: [modelFact(like, "aspectRatio", plainNumber(width / height))] };
  },

  /** The part of a drawable that its level shows. */
  clippedByLevel({ rule, given, near, around, like }) {
    const [level, bounds] = [numberOf(around(rule.level, "the level of the drawable"), rule.level), sizeOf(around(rule.bounds, "the size of the drawable"), "the drawable")];
    const flags = flagsOf(given("clipOrientation"));
    const share = (name, length) => (flags.includes(name) ? (length * level) / FULL_LEVEL : length);
    const rect = boxIn(flagsOf(near("gravity") ?? "left"), bounds, { width: share("horizontal", bounds.width), height: share("vertical", bounds.height) });
    const inset = { top: rect.top, right: bounds.width - rect.right, bottom: bounds.height - rect.bottom, left: rect.left };
    return { gives: [modelFact(like, "clipShape", insetClip(inset, "px"))] };
  },

  /** A drawable that shrinks as its level falls. */
  scaledByLevel({ rule, given, around, like }) {
    // Without a level of the app the drawable stands at the one it starts with.
    const level = numberOf(around.ifGiven(rule.level) ?? given("level") ?? around(rule.level, "the level of the drawable"), rule.level);
    const bounds = sizeOf(around(rule.bounds, "the size of the drawable"), "the drawable");
    const least = given("useIntrinsicSizeAsMinimum") === true ? sizeOf(around(rule.picture, "the size of the picture"), "the picture") : { width: 0, height: 0 };
    const share = (name) => {
      const value = given(name);
      return value === undefined ? 0 : typeof value === "object" ? numberOf(value.value, name) / 100 : numberOf(value, name);
    };
    const length = (name, side) => bounds[side] - Math.trunc(((bounds[side] - least[side]) * (FULL_LEVEL - level) * share(name)) / FULL_LEVEL);
    const own = { width: length("scaleWidth", "width"), height: length("scaleHeight", "height") };
    const rect = boxIn(flagsOf(given("scaleGravity") ?? "left"), bounds, own);
    const place = { layout_x: rect.left, layout_y: rect.top, layout_width: own.width, layout_height: own.height };
    return { gives: Object.entries(place).map(([name, value]) => like(`R.attr.${name}`, value, { ...dp, on: "drawable" })) };
  },

  /** The padding of a drawable with states: one for all, or that of the state. */
  statePadding({ rule, given, around, like }) {
    const states = around(rule.paddings, "the padding of each state of the drawable");
    const list = Object.entries(states);
    const side = (padding, name) => numberOf(padding?.[name] ?? 0, name);
    const gives = (padding, more) => ["Left", "Top", "Right", "Bottom"].map((name) => like(`R.attr.padding${name}`, side(padding, name.toLowerCase()), { ...dp, direction: "ltr", ...more }));
    if (given("variablePadding") === true) return { gives: list.flatMap(([state, padding]) => gives(padding, state === "default" ? {} : { state })) };
    const widest = Object.fromEntries(["left", "top", "right", "bottom"].map((name) => [name, Math.max(...list.map(([, padding]) => side(padding, name)))]));
    return { gives: gives(widest) };
  },

  /** A group that lines up the visible edges of its children and not their boxes. */
  opticalBounds({ rule, given, around, like }) {
    if (given("layoutMode") !== "opticalBounds") return {};
    const insets = around(rule.insets, "the optical insets of the child");
    return { gives: ["Left", "Top", "Right", "Bottom"].map((name) => like(`R.attr.layout_margin${name}`, -numberOf(insets?.[name.toLowerCase()] ?? 0, name), { ...dp, direction: "ltr", on: "child" })) };
  },

  /** The place of an icon that a row leaves out. */
  iconSpace: ({ rule, given, like }) => ({ gives: [like(rule.gives, given("iconSpaceReserved") === true ? "invisible" : "gone", { on: "icon" })] }),

  /** The properties that a view takes on in each of its states. */
  stateAnimator({ rule, given, around, like }) {
    const file = given("stateListAnimator");
    if (file === null) return {};
    const states = Array.isArray(file) ? file : around(`R.animator.${String(file).replace(/^.*\//, "")}`, "the states of the animator");
    return {
      gives: states.flatMap(({ state, sets }) => Object.entries(sets).map(([name, value]) => like(`R.attr.${rule.properties[name] ?? name}`, value, { ...(typeof value === "number" && /elevation|translation/.test(name) ? dp : {}), ...(state ? { state } : {}) }))),
    };
  },

  /** The outline that casts the shadow of a view. */
  outline({ rule, given, near, like }) {
    const provider = given("outlineProvider");
    if (provider === "background") return {};
    if (provider === "none") return { gives: [like(rule.gives, 0, dp)], change: (fact) => (rule.shadows.includes(fact.path) ? { ...fact, dropped: true } : fact) };
    const back = near("background");
    if (back?.corners || (back?.shape ?? "rectangle") !== "rectangle") throw new Missing("The shadow follows the bounds of the view and its background another outline, for which the model has one");
    return {};
  },

  /** Whether children may draw outside their own box. */
  clippedChildren: ({ given, like }) => (given("clipChildren") === false ? {} : { gives: [modelFact(like, "clipShape", insetClip({ top: 0, right: 0, bottom: 0, left: 0 }, "dp"), "child")] }),

  /** A list of choices that hangs from another view. */
  otherAnchor({ rule, given, around, like }) {
    const anchor = around(`${rule.bounds}@${given("dropDownAnchor")}`, "the place of the view from which the list hangs");
    const own = around(rule.bounds, "the place of the view itself");
    const at = (name) => numberOf(anchor?.[name], name);
    const from = (name) => numberOf(own?.[name], name);
    return {
      gives: [
        like("R.attr.layout_x", at("left") - from("left"), { ...dp, on: "popup" }),
        like("R.attr.layout_y", at("bottom") - from("top"), { ...dp, on: "popup" }),
        like("R.attr.layout_width", at("right") - at("left"), { ...dp, on: "popup" }),
      ],
    };
  },

  /** The parts of an action bar that its options show. */
  barParts({ rule, given, like }) {
    const flags = flagsOf(given("displayOptions"));
    return { gives: Object.entries(rule.parts).map(([flag, on]) => like(rule.gives, flags.includes(flag) ? "visible" : "gone", { on })) };
  },

  /** The highlight of the pressed row, over or under the row. */
  selectorOrder: ({ given, like }) => ({ gives: [modelFact(like, "zIndex", plainNumber(given("drawSelectorOnTop") === true ? 1 : -1), "selector")] }),

  /** Bars that show where a view is scrolled to, which fade out when nothing scrolls. */
  fadingBars({ rule, given, near, around, like }) {
    if (given("fadeScrollbars") === false) return {};
    if (around(rule.scrolls, "whether the view is being scrolled") === true) return {};
    return { gives: [like(rule.gives, "none")], change: (fact) => (fact.path === rule.gives && near("scrollbars") ? { ...fact, dropped: true } : fact) };
  },

  /** The handle for fast scrolling, which only a long list shows. */
  fastScroll({ rule, given, near, around, like }) {
    if (given("fastScrollEnabled") !== true) return { gives: [like(rule.gives, "gone", { on: "fastScroll" })] };
    const isLong = numberOf(around(rule.items, "how many items the list has"), rule.items) / numberOf(around(rule.shown, "how many of them it shows"), rule.shown) >= rule.pages;
    const isShown = isLong && (near("fastScrollAlwaysVisible") === true || around(rule.scrolls, "whether the list is being scrolled") === true);
    return { gives: [like(rule.gives, isShown ? "visible" : "gone", { on: "fastScroll" })] };
  },

  /** The place of the text that the handle for fast scrolling shows. */
  fastScrollText({ rule, given, around, like }) {
    const list = numberOf(around(rule.list, "the size of the list")?.height, "height");
    const half = numberOf(around(rule.text, "the size of the text of the handle")?.height, "height") / 2;
    const middle = numberOf(around(rule.thumb, "the middle of the handle"), rule.thumb);
    const wanted = { atThumb: middle, aboveThumb: middle - half, floating: 0 }[given("fastScrollOverlayPosition")];
    if (wanted === undefined) throw new Missing("The place of the text is not one of atThumb, aboveThumb and floating");
    return { gives: [like(rule.gives, Math.min(Math.max(wanted, half), list - half) - half, { ...dp, on: "fastScroll/text" })] };
  },

  /** The track of the handle for fast scrolling: as long as the list, or shorter by half a handle
   * at each end, where the middle of the handle stops. */
  fastScrollTrack({ rule, given, around, like }) {
    const place = given("thumbPosition");
    if (place === "inside") return {};
    if (place !== "midpoint") throw new Missing("The place of the handle is not one of midpoint and inside");
    const half = numberOf(around(rule.thumb, "the size of the handle")?.height, "height") / 2;
    return { gives: rule.gives.map((path) => like(path, half, { ...dp, on: "fastScroll/track" })) };
  },

  /** Rows above or below the items of a list, with the room for a line but without the line. */
  plainRows({ rule, read, facts, like }) {
    if (read.at(-1).value !== false) return {};
    const line = facts.findLast(({ path }) => path === rule.gives);
    if (line?.value?.drawable !== "shape") throw new Missing("The facts do not include the divider of the list");
    return { gives: [like(rule.gives, { ...line.value, solid: [0, 0, 0, 0] }, { on: rule.on, owner: "ListView" })] };
  },

  /** The parts of a text that the system finds to be links. */
  foundLinks({ rule, given, around, like }) {
    const kinds = flagsOf(given("autoLink"));
    if (kinds.includes("none")) return {};
    const links = around(rule.links, "the links in the text");
    if (!Array.isArray(links)) throw new Missing(`${rule.links} is not a list of links`);
    return {
      gives: links.filter(({ kind }) => kinds.includes("all") || kinds.includes(kind)).flatMap((link, index) => [
        modelFact(like, "textDecorationLine", { kind: "keyword", value: "underline" }, `link-${index + 1}`),
        like(rule.gives, around(rule.color, "the color of links"), { on: `link-${index + 1}` }),
      ]),
    };
  },

  /** The file of a font family that fits the wanted weight and slant best. */
  fontFile({ rule, read, facts, around, like }) {
    const files = new Map();
    for (const { path, value, on = "file-1" } of read) files.set(on, { ...files.get(on), [path.split(".").at(-1)]: value?.value ?? value });
    const wanted = (name) => facts.find(({ path, on }) => path === name && !on)?.value;
    const weight = wanted(rule.weight) ?? (flagsOf(wanted(rule.style)).includes("bold") ? 700 : 400);
    const isSlanted = flagsOf(wanted(rule.style)).includes("italic");
    // The match of the system: a hundred of weight counts 1 and the other slant counts 2.
    const farness = ({ fontWeight = 400, fontStyle = "normal" }) => Math.abs(fontWeight - weight) / 100 + ((fontStyle === "italic") === isSlanted ? 0 : 2);
    const [best] = [...files.values()].filter(({ font }) => font).sort((one, other) => farness(one) - farness(other));
    if (!best) throw new Missing("The facts do not include the file of the font");
    const face = best.ttcIndex === undefined ? best.font : `${best.font}#${best.ttcIndex}`;
    return { gives: [like(rule.gives, around(`${rule.name}@${face}`, `the family name in the font ${face}`), { on: undefined })] };
  },

  /** A text cursor drawn as a filled box of some width. */
  cursorBox({ given, like }) {
    const box = given("textCursorDrawable");
    if (box === null) return {};
    if (box?.drawable !== "shape" || !Array.isArray(box.solid)) throw new Missing("The text cursor is a picture, and the model has a cursor of one color");
    const width = box.size?.width;
    return { gives: [modelFact(like, "caretColor", colorValue(box.solid)), ...(width ? [modelFact(like, "caretWidth", lengthValue(width.value, width.unit))] : [])] };
  },

  /** Lines that reach at least as far up and down from the baseline as the font of the user's
   * language does (`Paint.getFontMetricsForLocale` in `StaticLayout.Builder.setMinimumFontMetrics`).
   * The strut of a line shares its spare height, so the metrics of the view's own font count too. */
  languageLine({ rule, given, around, like }) {
    if (given("useLocalePreferredLineHeightForMinimum") !== true) return {};
    const extents = (name, what) => {
      const metrics = around(name, what);
      return ["ascent", "descent"].map((side) => numberOf(metrics?.[side], `the ${side} in ${what}`));
    };
    const size = numberOf(around(rule.own, "the metrics of the view's font")?.size, "the size of the view's font");
    const own = extents(rule.own, "the metrics of the view's font");
    const [up, down] = extents(rule.locale, "the metrics of the font for the user's language").map((length, at) => Math.max(length - own[at], 0));
    if (up + down === 0) return {};
    const strut = { lineStrutLineHeight: (own[0] + own[1] + up + down) / size, lineStrutLeadingDistribution: up / (up + down), lineStrutLeading: 0 };
    return { gives: Object.entries(strut).map(([property, value]) => modelFact(like, property, plainNumber(sixDecimals(value)))) };
  },
};
