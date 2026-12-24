// Widgets with a text direction of their own. It says which side `start` is for what the
// widget itself places, while the text inside keeps the direction around the widget.
import { Missing } from "./missing-fact.mjs";

/** A turn around the vertical axis, as the matrix that Flutter stores by columns. */
const MIRROR = [-1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const negative = (node) => (isObject(node) ? { ...node, value: -node.value } : -node);

const OTHER = { start: "end", topStart: "topEnd", bottomStart: "bottomEnd" };
const OTHERS = Object.fromEntries(Object.entries(OTHER).flatMap(([one, two]) => [[one, two], [two, one]]));

/** A value that names its sides by the reading order, read in the other order. An alignment
 * has one member along the row, from -1 at the start to 1 at the end. */
function turned(value) {
  if (!isObject(value)) return value;
  if ("y" in value && "start" in value) return { ...value, start: negative(value.start) };
  // A corner has two members of its own, such as `topStart.x`.
  const other = (name) => name.replace(/^[A-Za-z]+/, (side) => OTHERS[side] ?? side);
  return Object.fromEntries(Object.entries(value).map(([name, side]) => [other(name), side]));
}

const SIDES = { ltr: { start: "left", end: "right" }, rtl: { start: "right", end: "left" } };
const CORNER = /^(top|bottom)(Start|End)/;

/** The same with physical sides, for a shape that the reading order does not turn. */
function physical(value, order) {
  if (!isObject(value)) return value;
  const side = (word) => SIDES[order][word.toLowerCase()];
  if ("y" in value && "start" in value) {
    const { start, ...rest } = value;
    return { ...rest, x: order === "rtl" ? negative(start) : start };
  }
  const named = (name) => name.replace(CORNER, (_, edge, word) => edge + side(word).replace(/^./, (letter) => letter.toUpperCase()));
  return Object.fromEntries(Object.entries(value).map(([name, item]) => [named(name), item]));
}

const around = (fact) => {
  if (!["ltr", "rtl"].includes(fact.direction)) throw new Missing("It depends on the text direction around the element, and the facts do not include it");
  return fact.direction;
};

export const directionRules = {
  /** The alignment, insets and corners of the widget follow its own order. The model reads
   * them in the order around the widget. */
  ownSides({ rule, read, given }) {
    if (rule.physical) return { change: (fact) => ({ ...fact, value: physical(fact.value, given("textDirection")) }) };
    if (given("textDirection") === around(read[0])) return {};
    return { change: (fact) => ({ ...fact, value: turned(fact.value) }) };
  },

  /** The children of a row stand in the order of the widget's direction. */
  ownOrder({ rule, read, given, facts }) {
    if (given("textDirection") === around(read[0])) return {};
    const axis = facts.findLast(({ path }) => path.endsWith(".direction"))?.value ?? rule.axis;
    if (axis === undefined) throw new Missing("It depends on the axis of the children, and the facts do not include direction");
    const across = ({ path }) => rule.across.some((name) => path.endsWith(`.${name}`));
    const change = (fact) => (across(fact) && (axis === "vertical" || rule.axis) ? { ...fact, value: OTHERS[fact.value] ?? fact.value } : fact);
    if (axis === "vertical") return { change };
    return { gives: [{ ...read[0], path: rule.gives, value: "reversed" }], change };
  },

  /** The columns of a table stand in the order of its direction, and its cells read as the
   * text around it does. */
  ownColumns({ rule, read, given }) {
    const outside = around(read[0]);
    const own = given("textDirection");
    if (own === outside) return {};
    return { gives: [{ ...read[0], path: rule.gives, value: own }, { ...read[0], path: rule.gives, value: outside, on: "cell" }] };
  },

  /** A picture that turns around with the reading order follows the widget's own one. Where
   * that is not the order around it, it turns for good or never. */
  ownPicture({ rule, read, given, facts, like }) {
    const outside = around(read[0]);
    const own = given("textDirection");
    const turning = facts.findLast(({ path }) => path.endsWith(".matchTextDirection"));
    if (own === outside || turning?.value !== true) return {};
    const change = (fact) => (fact === turning ? { ...fact, value: false } : fact);
    if (own === "ltr") return { change };
    return { gives: [like(rule.gives.transform, MIRROR), like(rule.gives.around, { x: { value: 0 }, y: { value: 0 } })], change };
  },

  /** A moving offset along the reading order. */
  ownOffset({ given }) {
    if (given("textDirection") !== "rtl") return {};
    return { change: (fact) => (isObject(fact.value) && "dx" in fact.value ? { ...fact, value: { ...fact.value, dx: negative(fact.value.dx) } } : fact) };
  },

  /** The scrollbar of a view that scrolls down stands at the end of a line. */
  scrollbarSide({ rule, read, given, like }) {
    return { gives: [like(rule.gives, given(read[0].path.split(".").at(-1)) === "rtl" ? "left" : "right")] };
  },
};
