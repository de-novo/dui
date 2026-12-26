// Attributes of Android views, drawables, fonts and themes that change another part of the
// view, or that need the level of a drawable, the size of a picture or the files of a font.
//
// Facts: https://developer.android.com/reference/android/R.attr, and the classes in
// https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main (Apache-2.0):
// ClipDrawable, ScaleDrawable, StateListDrawable, FastScroller, ListView, ActionBar.
import { Missing } from "./missing-fact.mjs";
import { colorValue, insetClip, lengthValue, modelFact, plainNumber } from "./model-facts.mjs";
import { selection } from "./android-selection.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const select = (part, value) => selection({ part }, value);
const flagsOf = (value) => String(value ?? "");
const isLink = (value) => value !== null && typeof value === "object" && typeof value.api === "string" && value.api.startsWith("R.attr.");
const sizeOf = (value, what) => ({ width: numberOf(value?.width, `the width of ${what}`), height: numberOf(value?.height, `the height of ${what}`) });

function paddingOf(padding) {
  return Object.fromEntries(["left", "top", "right", "bottom"].map((k) => {
    const value = padding?.[k] ?? 0;
    return [k, typeof value === "object" ? value.value ?? null : value];
  }));
}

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
    const inset = select("clip", { level, bounds, axes: flagsOf(given("clipOrientation")), gravity: flagsOf(near("gravity") ?? "left") });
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
    const place = select("scale", { level, bounds, least, width: share("scaleWidth"), height: share("scaleHeight"), gravity: flagsOf(given("scaleGravity") ?? "left") });
    return { gives: Object.entries(place).map(([name, value]) => like(`R.attr.${name}`, value, { ...dp, on: "drawable" })) };
  },

  /** The padding of a drawable with states: one for all, or that of the state. */
  statePadding({ rule, given, around, like }) {
    const states = around(rule.paddings, "the padding of each state of the drawable");
    const list = Object.entries(states);
    const variable = given("variablePadding") === true;
    const rows = select("padding", { variable, states: list.map(([, padding]) => paddingOf(padding)) });
    return { gives: rows.flatMap((row, i) => {
      const state = variable && list[i][0];
      return Object.entries(row).map(([side, value]) => like("R.attr.padding" + side, value, { ...dp, direction: "ltr", ...(variable && state !== "default" ? { state } : {}) }));
    }) };
  },

  /** A group that lines up the visible edges of its children and not their boxes. */
  opticalBounds({ rule, given, around, like }) {
    if (given("layoutMode") !== "opticalBounds") return {};
    const insets = around(rule.insets, "the optical insets of the child");
    const [row] = select("optical", { states: [paddingOf(insets)] });
    return { gives: Object.entries(row).map(([side, value]) => like("R.attr.layout_margin" + side, value, { ...dp, direction: "ltr", on: "child" })) };
  },

  /** The place of an icon that a row leaves out. */
  iconSpace: ({ rule, given, like }) => ({ gives: [like(rule.gives, given("iconSpaceReserved") === true ? "invisible" : "gone", { on: "icon" })] }),

  /** The properties that a view takes on in each of its states. */
  stateAnimator({ rule, given, around, like }) {
    const file = given("stateListAnimator");
    if (file === null) return {};
    const states = Array.isArray(file) ? file : around(`R.animator.${String(file).replace(/^.*\//, "")}`, "the states of the animator");
    const entries = states.flatMap(({ state, sets }) => Object.entries(sets).map(([key, value]) => ({ key, state, value })));
    const fields = entries.map(({ key, value }) => ({ key, numeric: typeof value === "number" }));
    const plan = select("animator", { fields, properties: rule.properties });
    return { gives: plan.map(({ path, dp: length }, i) => {
      const { state, value } = entries[i];
      return like(path, value, { ...(length ? dp : {}), ...(state ? { state } : {}) });
    }) };
  },

  /** The outline that casts the shadow of a view. */
  outline({ rule, given, near, like }) {
    const provider = given("outlineProvider");
    if (provider === "background") return {};
    if (provider === "none") return { gives: [like(rule.gives, 0, dp)], change: (fact) => (rule.shadows.includes(fact.path) ? { ...fact, dropped: true } : fact) };
    const back = near("background");
    select("outline", { corners: !!back?.corners, shape: back?.shape ?? "rectangle" });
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
    const box = select("popup", { left: at("left"), x: from("left"), bottom: at("bottom"), y: from("top"), right: at("right") });
    return { gives: Object.entries(box).map(([key, value]) => like("R.attr." + key, value, { ...dp, on: "popup" })) };
  },

  /** The parts of an action bar that its options show. */
  barParts({ rule, given, like }) {
    const flags = flagsOf(given("displayOptions"));
    const states = select("bar", { flags, flagsOf: Object.keys(rule.parts) });
    return { gives: Object.values(rule.parts).map((on, i) => like(rule.gives, states[i], { on })) };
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
    const items = numberOf(around(rule.items, "how many items the list has"), rule.items);
    const shown = numberOf(around(rule.shown, "how many of them it shows"), rule.shown);
    const isLong = select("longList", { items, shown, pages: rule.pages });
    const isShown = isLong && (near("fastScrollAlwaysVisible") === true || around(rule.scrolls, "whether the list is being scrolled") === true);
    return { gives: [like(rule.gives, isShown ? "visible" : "gone", { on: "fastScroll" })] };
  },

  /** The place of the text that the handle for fast scrolling shows. */
  fastScrollText({ rule, given, around, like }) {
    const list = numberOf(around(rule.list, "the size of the list")?.height, "height");
    const height = numberOf(around(rule.text, "the size of the text of the handle")?.height, "height");
    const middle = numberOf(around(rule.thumb, "the middle of the handle"), rule.thumb);
    const top = select("thumb", { list, height, middle, position: String(given("fastScrollOverlayPosition")) });
    return { gives: [like(rule.gives, top, { ...dp, on: "fastScroll/text" })] };
  },

  /** The track of the handle for fast scrolling: as long as the list, or shorter by half a handle
   * at each end, where the middle of the handle stops. */
  fastScrollTrack({ rule, given, around, like }) {
    const place = given("thumbPosition");
    if (!select("track", { place })) return {};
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
    if (!select("links", { flags: kinds })) return {};
    const links = around(rule.links, "the links in the text");
    if (!Array.isArray(links)) throw new Missing(`${rule.links} is not a list of links`);
    const count = select("links", { flags: kinds, kinds: links.map(({ kind }) => kind) });
    return {
      gives: Array.from({ length: count }).flatMap((_, index) => [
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
    const weight = wanted(rule.weight);
    const list = [...files.values()];
    const choices = list.map(({ font, fontWeight = 400, fontStyle }) => ({ present: !!font, weight: Number(fontWeight), italic: fontStyle === "italic" }));
    const best = list[select("font", { files: choices, weight: weight == null ? undefined : Number(weight), style: flagsOf(wanted(rule.style)) })];
    const face = best.ttcIndex === undefined ? best.font : `${best.font}#${best.ttcIndex}`;
    return { gives: [like(rule.gives, around(`${rule.name}@${face}`, `the family name in the font ${face}`), { on: undefined })] };
  },

  /** A text cursor drawn as a filled box of some width. */
  cursorBox({ given, like }) {
    const box = given("textCursorDrawable");
    if (box === null) return {};
    select("cursor", { drawable: box?.drawable, solid: Array.isArray(box?.solid) });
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
    const locale = extents(rule.locale, "the metrics of the font for the user's language");
    const strut = select("language", { size, own, locale });
    if (!Object.keys(strut).length) return {};
    return { gives: Object.entries(strut).map(([property, value]) => modelFact(like, property, plainNumber(Number(value)))) };
  },
};
