// Read only the measurements that apply to this element. The viewport
// placement rules choose the axis, edges, lengths and paint order in Rust.
import { Missing } from "./missing-fact.mts";
import { place } from "./observations.mts";

const dp = { unit: "dp" };
const resolve = (viewport, value) => place({ viewport }, value);

/** A number of the surroundings, in density-independent pixels when it is a length. */
export function numberOf(value, name) {
  const found = typeof value === "object" && value ? value.value : value;
  if (!Number.isFinite(found)) throw new Missing(`${name} is not one number`);
  return found;
}
const read = (around, name, what) => numberOf(around(name, what), name);
const nameOf = (facts) => facts[0].path.split(".").at(-1);
const viewportSize = (around, rule) => read(around, rule.viewport, "the size of the viewport");

// Long lists cross the WASM boundary in groups. Keep original source
// objects here, including when a carousel starts before its first item.
export function viewportItems(kind, input) {
  const result = resolve(kind, input);
  if (result.invalidLength) throw new RangeError("Invalid array length");
  let page = result;
  while (page.next !== undefined) {
    page = resolve(kind, { ...input, start: page.next, empty: page.empty });
    result.items.push(...page.items);
  }
  return { ...page, items: result.items };
}

// Absent or null lengths are optional. Non-finite numbers must not become
// absent when JSON turns them into null.
function radiusOf(radius) {
  if (radius === undefined) return;
  return Object.fromEntries(Object.entries(radius ?? {}).filter(([, value]) => value != null));
}

export const scrollRules = {
  scrollStart({ rule, read: facts, facts: all, around, like }) {
    const offset = numberOf(facts.at(-1).value, nameOf(facts));
    const axis = resolve("scrollAxis", { offset, path: facts[0].path, axes: rule.axes, paths: all.map((fact) => fact.path) });
    if (!axis) return {};
    const direction = axis.direction && around(axis.direction, "whether the content begins at the left");
    const density = direction === "rtl" ? undefined : read(around, rule.density, "the pixels of the screen in one dp");
    const model = resolve("scrollStart", { property: axis.property, offset, direction, density: Object.is(density, -0) ? "-0" : density });
    if (typeof model.value.value === "string") model.value.value = Number(model.value.value);
    return { gives: [like("model", undefined, { model })] };
  },

  zeroOffset({ rule, read: facts, given, near, take, around, like }) {
    const share = numberOf(given(nameOf(facts)), "anchor");
    if (share === 0) return {};
    const axis = near("scrollDirection") ?? rule.axis;
    const own = near("padding");
    if (own !== undefined) take("padding");
    const viewport = viewportSize(around, rule);
    const edge = resolve("zeroOffset", { share, viewport, axis, start: own?.start ?? undefined, top: own?.top ?? undefined });
    return { gives: [like(rule.gives, { ...own, ...edge })] };
  },

  pageEnds({ rule, given, near, around, like }) {
    const fraction = near("viewportFraction");
    if (fraction === undefined) throw new Missing("It adds the room beside the first page, and the facts do not include viewportFraction");
    if (given("padEnds") === false || fraction >= 1) return {};
    const share = numberOf(fraction, "viewportFraction");
    const viewport = viewportSize(around, rule);
    const room = resolve("pageEnds", { share, viewport, axis: near("scrollDirection") ?? rule.axis });
    return { gives: [like(rule.gives, room)] };
  },

  fillRemaining({ rule, given, around, like }) {
    const viewport = viewportSize(around, rule);
    const before = read(around, rule.before, "the length of the content before it");
    const { least, fixed } = resolve("fillRemaining", { viewport, before, scrollBody: given("hasScrollBody") });
    return { gives: [least ? like(rule.least, least) : like(rule.fixed, fixed, dp)] };
  },

  shrinkingHeader({ rule, given, near, around, like, take }) {
    const max = near("maxExtent");
    if (max === undefined) throw new Missing("The header shrinks from maxExtent, and the facts do not include it");
    take("maxExtent");
    const least = numberOf(given("minExtent"), "minExtent");
    const most = numberOf(max, "maxExtent");
    const offset = read(around, rule.offset, "how far the header is scrolled");
    return { gives: [like(rule.gives, Number(resolve("shrinkingHeader", { least, most, offset })), dp)] };
  },

  clippedOverlap({ rule, given, near, take, around, like }) {
    const mode = given("clipOverlap");
    if (mode === "none") return {};
    const width = read(around, rule.width, "the width of the viewport");
    const extent = read(around, rule.extent, "the length of the sliver");
    const offset = read(around, rule.offset, "how far the sliver is scrolled");
    const overlap = read(around, rule.overlap, "how far the header above covers it");
    const clip = resolve("clippedOverlap", { mode, width, extent, offset, overlap, radius: radiusOf(near("borderRadius")) });
    if (!clip) return {};
    if (clip.roundRect) take("borderRadius");
    return { gives: [like(rule.gives, clip)] };
  },

  collapsingBackground({ rule, given, around, like }) {
    const mode = given("collapseMode");
    if (mode === "none") return {};
    const [now, least, most] = rule.extents.map((name) => read(around, name, "the heights of the bar"));
    const top = resolve("collapsingBackground", { mode, now, least, most });
    return { gives: [like(rule.gives, Number(top), { ...dp, on: rule.on })] };
  },

  restingBackground({ rule, read: facts, given, around, like }) {
    if (given(nameOf(facts)) === false) return {};
    const offset = read(around, rule.offset, "how far the page is scrolled");
    if (!resolve("restingBackground", { offset })) return {};
    return { gives: rule.gives.map(({ path, value }) => like(path, value)) };
  },

  middleTitle({ rule, given, around, like }) {
    if (given("alwaysShowMiddle") !== false) return {};
    const [least, most, offset] = [rule.least, rule.most, rule.offset].map((name) => read(around, name, "the heights of the bar and how far it is scrolled"));
    const opacity = resolve("middleTitle", { least, most, offset, early: rule.early });
    return { gives: opacity === null ? [] : [like(rule.gives, opacity, { on: rule.on })] };
  },

  shrinkingRow({ rule, given, around, like }) {
    if (given("bottomMode") === "always") return {};
    const height = numberOf(around(rule.size, "the height of the row")?.height, rule.size);
    const offset = read(around, rule.offset, "how far the page is scrolled");
    return { gives: [like(rule.gives, resolve("shrinkingRow", { height, offset }), { ...dp, on: rule.on })] };
  },

  columnsByWidth({ rule, given, near, around, like }) {
    const width = read(around, rule.width, "the width of the grid");
    const between = near("crossAxisSpacing");
    const most = given("maxCrossAxisExtent");
    return { gives: [like(rule.gives, Number(resolve("columnsByWidth", { width, between, most })))] };
  },

  crossOrder({ rule, read: facts, given, like }) {
    return { gives: [like(rule.gives, resolve("crossOrder", String(given(nameOf(facts)))))] };
  },

  sliverStack({ rule, read: facts, given, around, like }) {
    if (Number.isInteger(facts[0].value)) return { gives: facts };
    const count = read(around, rule.count, "how many slivers the viewport shows");
    const { items } = viewportItems("sliverStack", { count, order: given("paintOrder"), each: rule.each });
    return { gives: items.map(({ value, on }) => like(rule.gives, value, { on })) };
  },
};
