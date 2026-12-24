// Widgets whose size depends on the room that the parent offers, on the size of the area they
// stand in, or on the size of their child.
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
/** The start of an axis in an alignment, which goes from -1 to 1. */
const START = { value: -1 };
const isWide = (name) => /width$/i.test(name);
const nameOf = ({ path }) => path.split(".").at(-1);

/** Whether the parent of the widget has no limit on the axis of an argument. */
function isOpen(rule, name, around) {
  const axis = isWide(name) ? "width" : "height";
  return around(rule.limits[axis], `whether the parent limits the ${axis}`) === false;
}

export const limitRules = {
  /** A limit that counts only where the parent has none. */
  limitWhenOpen({ rule, read, around, like }) {
    const limits = {};
    for (const fact of read) if (isOpen(rule, nameOf(fact), around)) limits[isWide(nameOf(fact)) ? "maxWidth" : "maxHeight"] = { value: numberOf(fact.value, fact.path), ...dp };
    return Object.keys(limits).length ? { gives: [like(rule.gives, limits)] } : {};
  },

  /** A size for where the parent has no limit; the widget fills the parent otherwise. */
  sizeWhenOpen({ rule, read, around, like }) {
    const size = (fact) => (isOpen(rule, nameOf(fact), around) ? [numberOf(fact.value, fact.path), dp] : ["infinity"]);
    return { gives: read.map((fact) => like(rule.gives[isWide(nameOf(fact)) ? "width" : "height"], ...size(fact))) };
  },

  /** A box as large as the room for it, or as its child. */
  ownRoom({ rule, given, like }) {
    return given("fit") === "max" ? { gives: [like(rule.gives.width, "infinity"), like(rule.gives.height, "infinity")] } : {};
  },

  /** A box between edges that are counted from the size of the area it moves in. */
  edgesInside({ rule, given, near, take, like }) {
    const [size, rect] = [given("size"), near("rect")];
    if (!rect) throw new Missing("It places the rect of the transition, and the facts do not include it");
    take("rect");
    const at = Object.fromEntries(Object.entries(rect).map(([name, value]) => [name, numberOf(value, name)]));
    const edges = { left: at.left, top: at.top, right: numberOf(size.width, "width") - at.right, bottom: numberOf(size.height, "height") - at.bottom };
    return { gives: Object.entries(edges).map(([edge, value]) => like(`${rule.gives}.${edge}`, value, dp)) };
  },

  /** A row of a tree stands as many steps in as the row is deep. */
  treeStep({ rule, given, around, like }) {
    const step = given("indentation");
    const wide = numberOf(around(rule.depth, "how deep the row is in the tree"), rule.depth) * numberOf(rule.steps[step] ?? step, "indentation");
    return wide ? { gives: [like(rule.gives, { start: { value: wide, ...dp } })] } : {};
  },

  /** A distance from an edge that is moved itself. */
  movedEdge({ rule, given, near, take, like }) {
    const own = near(rule.with);
    if (own !== undefined) take(rule.with);
    return { gives: [like(rule.gives, numberOf(given("edgeOffset"), "edgeOffset") + (own === undefined ? rule.usual : numberOf(own, rule.with)), { ...dp, on: rule.on, state: rule.state })] };
  },

  /** A running size transition shows a share of its child and cuts off the rest. The child
   * stands in that room as the widget aligns it, at the start of the other axis. */
  shareOfChild({ rule, read, given, near, around, like }) {
    const axis = near("axis") ?? "vertical";
    const size = around(rule.child, "the size of the child");
    const share = (name) => (given(name) === undefined || given(name) === null ? undefined : Math.max(0, numberOf(given(name), name)));
    const [own, other] = axis === "vertical" ? ["height", "width"] : ["width", "height"];
    const shares = { [own]: share("sizeFactor"), [other]: share("fixedCrossAxisSizeFactor") };
    const gives = Object.entries(shares).filter(([, value]) => value !== undefined).map(([side, value]) => like(rule.gives[side], value * numberOf(size?.[side], rule.child), dp));
    if (gives.length === 0 && read.every((fact) => nameOf(fact) === "fixedCrossAxisSizeFactor")) return {};
    const along = numberOf(given("axisAlignment") ?? 0, "axisAlignment");
    const place = given("alignment") ?? (axis === "vertical" ? { start: START, y: { value: along } } : { start: { value: along }, y: START });
    return { gives: [...gives, like(rule.gives.clip, "hardEdge"), like(rule.gives.align, place)] };
  },

  /** The place of a child in the box of its parent. */
  placeInParent({ rule, given, like }) {
    const { dx, dy } = given("offset") ?? {};
    return { gives: [like(`${rule.gives}.left`, numberOf(dx, "dx"), dp), like(`${rule.gives}.top`, numberOf(dy, "dy"), dp)] };
  },
};
