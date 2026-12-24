// Attributes of Android view groups whose meaning needs the other children: the columns of a
// table, the margins and weights of a grid, the weights of a row, and siblings that are gone.
// The caller gives sizes of the laid-out views; the rules calculate as the view groups do.
//
// Facts: https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/widget/
// (Apache-2.0): TableLayout, GridLayout, LinearLayout, RelativeLayout, FrameLayout.
import { Missing } from "./missing-fact.mjs";
import { modelFact, plainNumber } from "./model-facts.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const nameOf = ({ path }) => path.split(".").at(-1);
const sum = (list) => list.reduce((total, item) => total + item, 0);

/** Which of `count` columns a text such as `0,2` or `*` names. */
function columnsOf(text, count) {
  if (text === undefined || text === null) return [];
  if (text === "*") return Array.from({ length: count }, (_, column) => column);
  return String(text).split(",").map((item) => Number(item.trim())).filter((column) => Number.isInteger(column) && column >= 0);
}

/** The widths of a table's columns after it takes in the room that is left, or gives some up. */
function sharedWidths(widths, columns, room) {
  const named = columns.filter((column) => column < widths.length);
  if (!named.length) return widths;
  const total = room - sum(widths);
  const each = Math.trunc(total / columns.length);
  const reclaimed = columns.length > named.length ? Math.trunc(((columns.length - named.length) * each) / named.length) : 0;
  return widths.map((width, column) => (named.includes(column) ? Math.max(0, width + each + reclaimed) : width));
}

/** The first place of every column line that keeps each child as wide as it is. Without an
 * order the lines may lie in any order that the children allow. */
function linesOf(children, count, isOrdered) {
  const arcs = children.map(({ from, span, size }) => [from, from + span, size]);
  if (isOrdered) for (let line = 0; line < count; line++) arcs.push([line, line + 1, 0]);
  const lines = Array(count + 1).fill(0);
  for (let round = 0; round <= count; round++) for (const [from, to, size] of arcs) lines[to] = Math.max(lines[to], lines[from] + size);
  return lines;
}

/** The lines when the children with a weight share the room that is left. */
function weightedLines(children, count, isOrdered, room) {
  const weight = sum(children.map((child) => child.weight));
  const plain = linesOf(children, count, isOrdered);
  if (weight === 0 || plain[count] >= room) return plain;
  const grown = (extra) => linesOf(children.map((child) => ({ ...child, size: child.size + (extra * child.weight) / weight })), count, isOrdered);
  let [least, most] = [0, room * children.length];
  for (let step = 0; step < 60; step++) {
    const middle = (least + most) / 2;
    if (grown(middle)[count] <= room) least = middle;
    else most = middle;
  }
  return grown(least).map((line) => Number(line.toFixed(3)));
}

const AXES = {
  column: { at: "column", span: "columnSpan", weight: "layout_columnWeight", order: "columnOrderPreserved", size: "width", place: "layout_x", extent: "layout_width" },
  row: { at: "row", span: "rowSpan", weight: "layout_rowWeight", order: "rowOrderPreserved", size: "height", place: "layout_y", extent: "layout_height" },
};
const PARENT_EDGE = {
  layout_toLeftOf: "Right", layout_toRightOf: "Left", layout_toStartOf: "End", layout_toEndOf: "Start", layout_above: "Bottom", layout_below: "Top",
  layout_alignLeft: "Left", layout_alignRight: "Right", layout_alignStart: "Start", layout_alignEnd: "End", layout_alignTop: "Top", layout_alignBottom: "Bottom",
};

export const androidParentRules = {
  /** Columns that a table hides, stretches over the room left, or shrinks into the room. */
  tableColumns({ rule, given, around, like }) {
    const hidden = columnsOf(given("collapseColumns"), 0);
    const gives = hidden.map((column) => like(rule.gives.visibility, "gone", { on: `column-${column + 1}` }));
    if (given("stretchColumns") === undefined && given("shrinkColumns") === undefined) return { gives };
    const natural = around(rule.columns, "the widths of the columns by their content");
    if (!Array.isArray(natural)) throw new Missing(`${rule.columns} is not a list of widths`);
    const room = numberOf(around(rule.width, "the width of the table"), rule.width);
    const widths = natural.map((width, column) => (hidden.includes(column) ? 0 : numberOf(width, rule.columns)));
    const change = sum(widths) > room ? "shrinkColumns" : "stretchColumns";
    const shared = sharedWidths(widths, columnsOf(given(change), widths.length), room);
    return { gives: [...gives, ...shared.flatMap((width, column) => (hidden.includes(column) ? [] : [like(rule.gives.width, width, { ...dp, on: `column-${column + 1}` })]))] };
  },

  /** The gap that a grid leaves around children without margins of their own. */
  usualMargins({ rule, given, like }) {
    return given("useDefaultMargins") === true ? { gives: [like(rule.gives, rule.usual, { ...dp, on: "child" })] } : {};
  },

  /** A grid that lines up the boxes of its children gives all in one column its widest margin. */
  groupMargins({ rule, given, around, like }) {
    if (given("alignmentMode") !== "alignBounds") return {};
    const children = around(rule.children, "the places and margins of the children");
    const widest = (child, name, axis) => Math.max(...children.filter((other) => other[axis] === child[axis]).map((other) => numberOf(other[name] ?? 0, name)));
    const margins = { Left: "column", Right: "column", Top: "row", Bottom: "row" };
    return {
      gives: children.flatMap((child, index) =>
        Object.entries(margins).map(([side, axis]) => like(`${rule.gives}${side}`, widest(child, side.toLowerCase(), axis), { ...dp, on: `child-${index + 1}` })),
      ),
    };
  },

  /** The lines of a grid with weights, or without a fixed order: the places of its children. */
  gridLines({ rule, read, facts, around, like }) {
    const axis = AXES[rule.axis];
    const children = around(rule.children, "the places and sizes of the children");
    const own = (index) => facts.findLast(({ path, on }) => path.endsWith(axis.weight) && on === `child-${index + 1}`)?.value;
    const list = children.map((child, index) => ({ from: child[axis.at], span: child[axis.span] ?? 1, size: numberOf(child[axis.size], axis.size), weight: own(index) ?? 0 }));
    const isOrdered = read.findLast(({ path }) => nameOf({ path }) === axis.order)?.value !== false;
    const room = list.some(({ weight }) => weight > 0) ? numberOf(around(rule.room, "the room for the grid"), rule.room) : 0;
    const lines = weightedLines(list, Math.max(...list.map(({ from, span }) => from + span)), isOrdered, room);
    return {
      gives: list.flatMap(({ from, span, size, weight }, index) => [
        like(`${rule.gives}.${axis.place}`, lines[from], { ...dp, on: `child-${index + 1}` }),
        // A child with a weight fills its cell.
        like(`${rule.gives}.${axis.extent}`, weight > 0 ? lines[from + span] - lines[from] : size, { ...dp, on: `child-${index + 1}` }),
      ]),
    };
  },

  /** A row whose weights are parts of a given sum leaves the rest of its room empty. */
  weightSum({ rule, given, facts }) {
    const whole = numberOf(given("weightSum"), "weightSum");
    const weights = facts.filter(({ path }) => path === rule.weight);
    if (whole <= 0) return {};
    if (!weights.length) throw new Missing("The facts do not include the weights of the children");
    if (sum(weights.map(({ value }) => value)) > whole) throw new Missing("The weights of the children are more than their sum, so the children leave the row");
    return { change: (fact) => (fact.path === rule.weight ? modelFact((path, value, more) => ({ ...fact, unit: undefined, ...more, path, value }), "grow", plainNumber(fact.value / whole)) : fact) };
  },

  /** Every child with a weight is at least as long as the longest child. */
  largestChild({ rule, given, facts, around, like }) {
    if (given("measureWithLargestChild") !== true) return {};
    const orientation = facts.findLast(({ path }) => path === rule.orientation)?.value ?? "horizontal";
    const side = orientation === "vertical" ? "height" : "width";
    const longest = numberOf(around(rule.child, "the size of the longest child")?.[side], side);
    const weighted = facts.filter(({ path, value }) => path === rule.weight && value > 0);
    return { gives: weighted.map(({ on }) => like(rule.gives[side], longest, { ...dp, on })) };
  },

  /** A frame that also makes room for the children that are gone. */
  goneChildren({ rule, given, around, like }) {
    if (given("measureAllChildren") !== true) return {};
    const { width, height } = around(rule.child, "the size of the largest child that is gone") ?? {};
    return { gives: [like(rule.gives.width, numberOf(width, "width"), dp), like(rule.gives.height, numberOf(height, "height"), dp)] };
  },

  /** The gravity of a group moves all children together, except one that keeps its place. */
  ignoredGravity({ rule, near, around, like }) {
    const gravity = String(near("gravity") ?? "").split("|");
    const [room, content] = [rule.room, rule.content].map((name) => around(name, "the size of the group and of its content"));
    const share = (middle, end) => (gravity.some((item) => [middle, "center"].includes(item)) ? 0.5 : gravity.some((item) => end.includes(item)) ? 1 : 0);
    const move = (side, part) => like(rule.gives[side], (numberOf(room?.[side], side) - numberOf(content?.[side], side)) * part, { ...dp, on: "otherChildren" });
    return {
      gives: [move("width", share("center_horizontal", ["end", "right"])), move("height", share("center_vertical", ["bottom"]))],
      change: (fact) => (fact.path === rule.gravity ? { ...fact, dropped: true } : fact),
    };
  },

  /** A child next to a sibling that is gone keeps to the edge of the parent instead. */
  goneSibling({ rule, given, facts, around, like }) {
    if (given("layout_alignWithParentIfMissing") !== true) return {};
    const replaced = facts.filter((fact) => {
      const id = Object.hasOwn(PARENT_EDGE, nameOf(fact)) && fact.value?.id;
      return id && around(`${rule.visibility}@${id}`, `whether the view ${id} is gone`) === "gone";
    });
    return {
      gives: replaced.map((fact) => like(`${rule.gives}${PARENT_EDGE[nameOf(fact)]}`, true)),
      change: (fact) => (replaced.includes(fact) ? { ...fact, dropped: true } : fact),
    };
  },
};
