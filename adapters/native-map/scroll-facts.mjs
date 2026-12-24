// What a scroll position, the size of a viewport or a share of it decides about a part of a
// scroll view. The lengths of the running view are facts of its surroundings.
import { Missing } from "./missing-fact.mjs";
import { lengthValue, modelFact } from "./model-facts.mjs";

const dp = { unit: "dp" };
const round = (value) => Number(value.toFixed(6)) + 0;
const clamp = (value, low, high) => Math.min(Math.max(value, low), high);
const length = (value) => ({ value: round(value), ...dp });

/** A number of the surroundings, in density-independent pixels when it is a length. */
export function numberOf(value, name) {
  const found = typeof value === "object" && value ? value.value : value;
  if (!Number.isFinite(found)) throw new Missing(`${name} is not one number`);
  return found;
}
const read = (around, name, what) => numberOf(around(name, what), name);
const isSideways = (near, rule) => (near("scrollDirection") ?? rule.axis) === "horizontal";
const nameOf = (facts) => facts[0].path.split(".").at(-1);

/** The radii of the corners `topLeft.x`, `topLeft.y` and so on, zero where one is left out. */
const cornersOf = (value) =>
  ["topLeft", "topRight", "bottomRight", "bottomLeft"].map((corner) => {
    const [x, y] = ["x", "y"].map((axis) => numberOf(value?.[`${corner}.${axis}`] ?? 0, "borderRadius"));
    return { x, y };
  });

export const scrollRules = {
  /** How far a view of Compose is scrolled, in pixels of the screen. A row that begins at the
   * right counts from there, and the model from the left. */
  scrollStart({ rule, read: facts, facts: all, around, like }) {
    const offset = numberOf(facts.at(-1).value, nameOf(facts));
    const axes = rule.axes.filter(({ path }) => all.some((fact) => fact.path === path));
    if (!axes.length) throw new Missing(`${facts[0].path} moves the content of a scroll view, and the facts do not include one`);
    if (offset === 0) return {};
    const [{ property, direction }] = axes;
    if (direction && around(direction, "whether the content begins at the left") === "rtl") throw new Missing("The content begins at the right, and the facts do not include its width");
    return { gives: [modelFact(like, property, lengthValue(offset / read(around, rule.density, "the pixels of the screen in one dp"), "dp"))] };
  },

  /** The zero offset of a viewport lies a share of its size away from its start. */
  zeroOffset({ rule, read: facts, given, near, take, around, like }) {
    const share = numberOf(given(nameOf(facts)), "anchor");
    if (share === 0) return {};
    const start = isSideways(near, rule) ? "start" : "top";
    const own = near("padding");
    if (own !== undefined) take("padding");
    const room = share * read(around, rule.viewport, "the size of the viewport") + numberOf(own?.[start] ?? 0, "padding");
    return { gives: [like(rule.gives, { ...own, [start]: length(room) })] };
  },

  /** Pages smaller than the viewport: the first one starts in the middle when it is padded. */
  pageEnds({ rule, given, near, around, like }) {
    const share = near("viewportFraction");
    if (share === undefined) throw new Missing("It adds the room beside the first page, and the facts do not include viewportFraction");
    if (given("padEnds") === false || share >= 1) return {};
    const room = length(((1 - numberOf(share, "viewportFraction")) / 2) * read(around, rule.viewport, "the size of the viewport"));
    return { gives: [like(rule.gives, isSideways(near, rule) ? { left: room, right: room } : { top: room, bottom: room })] };
  },

  /** The room that the slivers before this one leave in the viewport. */
  fillRemaining({ rule, given, around, like }) {
    const left = Math.max(0, read(around, rule.viewport, "the size of the viewport") - read(around, rule.before, "the length of the content before it"));
    return { gives: [given("hasScrollBody") === false ? like(rule.least, { minHeight: length(left) }) : like(rule.fixed, left, dp)] };
  },

  /** A pinned header between its two heights. */
  shrinkingHeader({ rule, given, near, around, like, take }) {
    const most = near("maxExtent");
    if (most === undefined) throw new Missing("The header shrinks from maxExtent, and the facts do not include it");
    take("maxExtent");
    const height = Math.max(numberOf(given("minExtent"), "minExtent"), numberOf(most, "maxExtent") - read(around, rule.offset, "how far the header is scrolled"));
    return { gives: [like(rule.gives, height, dp)] };
  },

  /** The part of a sliver that a pinned header above it leaves free. A rounded clip either
   * loses its covered corners or moves down with them. */
  clippedOverlap({ rule, given, near, take, around, like }) {
    const mode = given("clipOverlap");
    if (mode === "none") return {};
    const [width, extent] = [read(around, rule.width, "the width of the viewport"), read(around, rule.extent, "the length of the sliver")];
    const scrolled = read(around, rule.offset, "how far the sliver is scrolled");
    const covered = Math.max(0, read(around, rule.overlap, "how far the header above covers it"));
    const radius = near("borderRadius");
    const radii = radius === undefined ? undefined : cornersOf(radius);
    const [tl, tr, br, bl] = radii ?? [];
    const rounded = radii && mode === "preserveShape" ? Math.max(tl.y, tr.y) + Math.max(bl.y, br.y) : 0;
    const free = Math.max(0, extent - rounded);
    const top = Math.max(0, clamp(free - scrolled, -Math.min(free, scrolled), covered) + scrolled);
    if (top === 0) return {};
    const rect = { left: 0, top: round(top), right: width, bottom: extent };
    if (radii) take("borderRadius");
    return { gives: [like(rule.gives, radii ? { roundRect: { rect, radii } } : { rect })] };
  },

  /** Where the background of a collapsing bar stands while the bar shrinks. */
  collapsingBackground({ rule, given, around, like }) {
    const mode = given("collapseMode");
    if (mode === "none") return {};
    const [now, least, most] = rule.extents.map((name) => read(around, name, "the heights of the bar"));
    const share = most > least ? clamp(1 - (now - least) / (most - least), 0, 1) : 0;
    const top = mode === "pin" ? now - most : (-share * (most - least)) / 4;
    return { gives: [like(rule.gives, round(top), { ...dp, on: rule.on })] };
  },

  /** A bar without a background of its own while the page rests at its top. */
  restingBackground({ rule, read: facts, given, around, like }) {
    if (given(nameOf(facts)) === false || read(around, rule.offset, "how far the page is scrolled") > 0) return {};
    return { gives: rule.gives.map(({ path, value }) => like(path, value)) };
  },

  /** The title in the middle of a bar hides while the large title shows. */
  middleTitle({ rule, given, around, like }) {
    if (given("alwaysShowMiddle") !== false) return {};
    const [least, most, offset] = [rule.least, rule.most, rule.offset].map((name) => read(around, name, "the heights of the bar and how far it is scrolled"));
    return { gives: offset < most - least - rule.early ? [like(rule.gives, 0, { on: rule.on })] : [] };
  },

  /** A row under a bar that the first scrolling uses up. */
  shrinkingRow({ rule, given, around, like }) {
    if (given("bottomMode") === "always") return {};
    const height = numberOf(around(rule.size, "the height of the row")?.height, rule.size);
    return { gives: [like(rule.gives, clamp(height - read(around, rule.offset, "how far the page is scrolled"), 0, height), { ...dp, on: rule.on })] };
  },

  /** The columns of a grid whose cells are at most this wide. */
  columnsByWidth({ rule, given, near, around, like }) {
    const width = read(around, rule.width, "the width of the grid");
    const between = near("crossAxisSpacing");
    const most = numberOf(given("maxCrossAxisExtent"), "maxCrossAxisExtent") + (between === undefined ? 0 : numberOf(between, "crossAxisSpacing"));
    return { gives: [like(rule.gives, Math.max(1, Math.ceil(width / most)))] };
  },

  /** The reading order across the scroll axis. */
  crossOrder({ rule, read: facts, given, like }) {
    const order = { right: "ltr", left: "rtl" }[given(nameOf(facts))];
    if (!order) throw new Missing("It orders the rows of a view that scrolls sideways, and the model has no order for them");
    return { gives: [like(rule.gives, order)] };
  },

  /** Which of two overlapping slivers lies on top: each later one, or each earlier one. A
   * number is the place of one sliver in that order. */
  sliverStack({ rule, read: facts, given, around, like }) {
    if (Number.isInteger(facts[0].value)) return { gives: facts };
    const count = read(around, rule.count, "how many slivers the viewport shows");
    const isFirstTop = given("paintOrder") === "firstIsTop";
    return { gives: Array.from({ length: count }, (_, at) => like(rule.gives, isFirstTop ? count - at : at + 1, { on: `${rule.each}-${at + 1}` })) };
  },
};
