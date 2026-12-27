// Attributes of Android views, drawables, fonts and themes that change another part of the
// view, or that need the level of a drawable, the size of a picture or the files of a font.
//
// Facts: https://developer.android.com/reference/android/R.attr, and the classes in
// https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main (Apache-2.0):
// ClipDrawable, ScaleDrawable, StateListDrawable, FastScroller, ListView, ActionBar.
import { Missing } from "./missing-fact.mjs";
import { selection } from "./android-selection.mjs";
import { numberOf } from "./scroll-facts.mjs";

const select = (part, value) => selection({ part }, value);
const plan = (write, value) => select({ write }, value);
const flagsOf = (value) => String(value ?? "");
const sizeOf = (value, what) => ({ width: numberOf(value?.width, `the width of ${what}`), height: numberOf(value?.height, `the height of ${what}`) });

// Pass measurements and indices to Rust. Keep SDK objects, state references
// and the source of each write on the same side of the boundary as like().
export function partFacts(kind, input, like, observed) {
  let reply = plan(kind, input);
  if (reply.needDark) {
    const [r, g, b] = observed().value;
    reply = plan(kind, { ...input, dark: [r, g, b] });
  }
  const facts = Array.isArray(reply) ? reply : reply.facts;
  if (!facts) return {};
  const gives = facts.map(({ path, value, source, useState, clearOn, face, solid, ...more }) => {
    if (source !== undefined) {
      const entry = observed(source, face);
      value = entry.value;
      if (useState) more.state = entry.state;
      if (solid) value = { ...value, solid };
    }
    if (clearOn) more.on = undefined;
    const model = more.model?.value;
    if (model) {
      // JSON cannot carry non-finite lengths or an explicit undefined.
      if (["number", "length"].includes(model.kind) && typeof model.value === "string") model.value = Number(model.value);
      if (model.kind === "color" && !Object.hasOwn(model, "value")) model.value = undefined;
      if (model.kind === "length" && !Object.hasOwn(model, "unit")) model.unit = undefined;
    }
    return like(path, value, more);
  });
  if (!reply.drop?.length) return { gives };
  return { gives, change: (fact) => reply.drop.includes(fact.path) ? { ...fact, dropped: true } : fact };
}

function paddingOf(padding) {
  return Object.fromEntries(["left", "top", "right", "bottom"].map((k) => {
    const value = padding?.[k] ?? 0;
    return [k, typeof value === "object" ? value.value ?? null : value];
  }));
}

function share(value, name) {
  if (value === undefined) return;
  return typeof value === "object" ? { percent: numberOf(value.value, name) } : numberOf(value, name);
}

function fontField({ path, value, on: target = "file-1" }, labels) {
  // Distinct host keys keep their identity even when their strings are equal.
  if (!labels.has(target)) labels.set(target, String(labels.size));
  const on = labels.get(target);
  const raw = value?.value ?? value;
  // The JS SDK host supplies numeric coercion and the spelling of resource handles.
  if (path.endsWith(".fontWeight")) return { path, on, value: raw === undefined ? undefined : Number(raw) };
  if (path.endsWith(".font")) return { path, on, value: raw ? String(raw) : undefined };
  if (path.endsWith(".ttcIndex")) return { path, on, value: raw === undefined ? undefined : String(raw) };
  return { path, on, value: raw };
}

export const androidPartRules = {
  themed({ rule, read, around }) {
    const theme = around(`R.style.${String(read.at(-1).value).replace(/^.*\//, "")}`, "the values of the theme");
    const pick = (node) => {
      if (Array.isArray(node)) return node.map(pick);
      if (node === null || typeof node !== "object") return node;
      if (typeof node.api === "string") {
        const { key } = plan("themeLink", node.api);
        if (key !== undefined) return Object.hasOwn(theme, key) ? theme[key] : node;
      }
      return Object.fromEntries(Object.entries(node).map(([name, item]) => [name, pick(item)]));
    };
    return { change: (fact) => plan("themeScope", { scope: rule.on, on: fact.on }) ? { ...fact, value: pick(fact.value) } : fact };
  },

  ratioOfPicture({ rule, given, around, like }) {
    if (given("adjustViewBounds") !== true) return {};
    const { width, height } = sizeOf(around(rule.picture, "the size of the picture"), "the picture");
    return partFacts("ratioOfPicture", { width, height: Object.is(height, -0) ? "-0" : height }, like);
  },

  clippedByLevel({ rule, given, near, around, like }) {
    const level = numberOf(around(rule.level, "the level of the drawable"), rule.level);
    const bounds = sizeOf(around(rule.bounds, "the size of the drawable"), "the drawable");
    return partFacts("clippedByLevel", { level, bounds, axes: flagsOf(given("clipOrientation")), gravity: flagsOf(near("gravity") ?? "left") }, like);
  },

  scaledByLevel({ rule, given, around, like }) {
    const level = numberOf(around.ifGiven(rule.level) ?? given("level") ?? around(rule.level, "the level of the drawable"), rule.level);
    const bounds = sizeOf(around(rule.bounds, "the size of the drawable"), "the drawable");
    const least = given("useIntrinsicSizeAsMinimum") === true ? sizeOf(around(rule.picture, "the size of the picture"), "the picture") : undefined;
    const width = share(given("scaleWidth"), "scaleWidth");
    const height = share(given("scaleHeight"), "scaleHeight");
    return partFacts("scaledByLevel", { level, bounds, least, width, height, gravity: flagsOf(given("scaleGravity") ?? "left") }, like);
  },

  statePadding({ rule, given, around, like }) {
    const list = Object.entries(around(rule.paddings, "the padding of each state of the drawable"));
    const variable = given("variablePadding") === true;
    return partFacts("statePadding", { variable, names: list.map(([name]) => name), states: list.map(([, padding]) => paddingOf(padding)) }, like);
  },

  opticalBounds({ rule, given, around, like }) {
    if (given("layoutMode") !== "opticalBounds") return {};
    const insets = around(rule.insets, "the optical insets of the child");
    return partFacts("opticalBounds", { states: [paddingOf(insets)] }, like);
  },

  iconSpace: ({ rule, given, like }) => partFacts("iconSpace", { gives: rule.gives, reserved: given("iconSpaceReserved") }, like),

  stateAnimator({ rule, given, around, like }) {
    const file = given("stateListAnimator");
    if (file === null) return {};
    const states = Array.isArray(file) ? file : around(`R.animator.${String(file).replace(/^.*\//, "")}`, "the states of the animator");
    const entries = states.flatMap(({ state, sets }) => Object.entries(sets).map(([key, value]) => ({ key, state, value })));
    const fields = entries.map(({ key, state, value }) => ({ key, state: !!state, numeric: typeof value === "number" }));
    return partFacts("stateAnimator", { fields, properties: rule.properties }, like, (i) => entries[i]);
  },

  outline({ rule, given, near, like }) {
    const provider = given("outlineProvider");
    const back = provider === "background" || provider === "none" ? undefined : near("background");
    return partFacts("outline", { provider, gives: rule.gives, shadows: rule.shadows, corners: !!back?.corners, shape: back?.shape ?? "rectangle" }, like);
  },

  clippedChildren: ({ given, like }) => partFacts("clippedChildren", { clip: given("clipChildren") }, like),

  otherAnchor({ rule, given, around, like }) {
    const anchor = around(`${rule.bounds}@${given("dropDownAnchor")}`, "the place of the view from which the list hangs");
    const own = around(rule.bounds, "the place of the view itself");
    const at = (name) => numberOf(anchor?.[name], name);
    const from = (name) => numberOf(own?.[name], name);
    return partFacts("otherAnchor", { left: at("left"), x: from("left"), bottom: at("bottom"), y: from("top"), right: at("right") }, like);
  },

  barParts({ rule, given, like }) {
    return partFacts("barParts", { flags: flagsOf(given("displayOptions")), parts: rule.parts, gives: rule.gives }, like);
  },

  selectorOrder: ({ given, like }) => partFacts("selectorOrder", { top: given("drawSelectorOnTop") }, like),

  fadingBars({ rule, given, near, around, like }) {
    if (given("fadeScrollbars") === false) return {};
    const scrolling = around(rule.scrolls, "whether the view is being scrolled");
    return partFacts("fadingBars", { gives: rule.gives, scrolling, hasBars: scrolling !== true && !!near("scrollbars") }, like);
  },

  fastScroll({ rule, given, near, around, like }) {
    const gives = rule.gives;
    if (given("fastScrollEnabled") !== true) return partFacts("fastScroll", { gives, long: false }, like);
    const items = numberOf(around(rule.items, "how many items the list has"), rule.items);
    const shown = numberOf(around(rule.shown, "how many of them it shows"), rule.shown);
    const long = select("longList", { items, shown, pages: rule.pages });
    const always = long && near("fastScrollAlwaysVisible") === true;
    const scrolling = long && !always && around(rule.scrolls, "whether the list is being scrolled") === true;
    return partFacts("fastScroll", { gives, long, always, scrolling }, like);
  },

  fastScrollText({ rule, given, around, like }) {
    const list = numberOf(around(rule.list, "the size of the list")?.height, "height");
    const height = numberOf(around(rule.text, "the size of the text of the handle")?.height, "height");
    const middle = numberOf(around(rule.thumb, "the middle of the handle"), rule.thumb);
    return partFacts("fastScrollText", { gives: rule.gives, list, height, middle, position: String(given("fastScrollOverlayPosition")) }, like);
  },

  fastScrollTrack({ rule, given, around, like }) {
    if (!select("track", { place: given("thumbPosition") })) return {};
    const height = numberOf(around(rule.thumb, "the size of the handle")?.height, "height");
    return partFacts("fastScrollTrack", { gives: rule.gives, height }, like);
  },

  plainRows({ rule, read, facts, like }) {
    if (read.at(-1).value !== false) return {};
    const line = facts.findLast(({ path }) => path === rule.gives);
    return partFacts("plainRows", { gives: rule.gives, on: rule.on, drawable: line?.value?.drawable }, like, () => line);
  },

  foundLinks({ rule, given, around, like }) {
    const flags = flagsOf(given("autoLink"));
    if (!select("links", { flags })) return {};
    const links = around(rule.links, "the links in the text");
    if (!Array.isArray(links)) throw new Missing(`${rule.links} is not a list of links`);
    const kinds = links.map(({ kind }) => kind);
    return partFacts("foundLinks", { flags, kinds, gives: rule.gives }, like, () => ({ value: around(rule.color, "the color of links") }));
  },

  fontFile({ rule, read, facts, around, like }) {
    const wanted = (name) => facts.find(({ path, on }) => path === name && !on)?.value;
    const weight = wanted(rule.weight);
    const labels = new Map();
    const fields = read.map((fact) => fontField(fact, labels));
    const input = { fields, gives: rule.gives, weight: weight == null ? undefined : Number(weight), style: flagsOf(wanted(rule.style)) };
    return partFacts("fontFile", input, like, (_, face) => ({ value: around(`${rule.name}@${face}`, `the family name in the font ${face}`) }));
  },

  cursorBox({ given, like }) {
    const box = given("textCursorDrawable");
    if (box === null) return {};
    const input = { drawable: box?.drawable, solid: Array.isArray(box?.solid) };
    if (input.solid) input.channels = box.solid;
    const width = box?.size?.width;
    if (width) {
      const value = Number(width.value);
      input.width = Number.isFinite(value) ? value : String(value);
      input.unit = width.unit;
    }
    return partFacts("cursorBox", input, like);
  },

  languageLine({ rule, given, around, like }) {
    if (given("useLocalePreferredLineHeightForMinimum") !== true) return {};
    const extents = (name, what) => {
      const metrics = around(name, what);
      return ["ascent", "descent"].map((side) => numberOf(metrics?.[side], `the ${side} in ${what}`));
    };
    const size = numberOf(around(rule.own, "the metrics of the view's font")?.size, "the size of the view's font");
    const own = extents(rule.own, "the metrics of the view's font");
    const locale = extents(rule.locale, "the metrics of the font for the user's language");
    return partFacts("languageLine", { size, own, locale }, like);
  },
};
