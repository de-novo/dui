// Attributes of Android view groups whose meaning needs the other children: the columns of a
// table, the margins and weights of a grid, the weights of a row, and siblings that are gone.
// The caller gives sizes of the laid-out views; the rules calculate as the view groups do.
//
// Facts: https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/widget/
// (Apache-2.0): TableLayout, GridLayout, LinearLayout, RelativeLayout, FrameLayout.
import { Missing } from "./missing-fact.mjs";
import { selection } from "./android-selection.mjs";
import { modelFact, plainNumber } from "./model-facts.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const nameOf = ({ path }) => path.split(".").at(-1);
const select = (parent, value) => selection({ parent }, value);
// Number coercion belongs to the caller's language, including empty
// fields and numeric prefixes in a comma-separated column list.
const columns = (v) => v == null || v === "*" ? v : String(v).split(",").map(Number);

const AXES = {
  column: { at: "column", span: "columnSpan", weight: "layout_columnWeight", order: "columnOrderPreserved", size: "width", place: "layout_x", extent: "layout_width" },
  row: { at: "row", span: "rowSpan", weight: "layout_rowWeight", order: "rowOrderPreserved", size: "height", place: "layout_y", extent: "layout_height" },
};
export const androidParentRules = {
  /** Columns that a table hides, stretches over the room left, or shrinks into the room. */
  tableColumns({ rule, given, around, like }) {
    const hidden = select("columns", columns(given("collapseColumns")) ?? []);
    const gives = hidden.map((column) => like(rule.gives.visibility, "gone", { on: `column-${column + 1}` }));
    if (given("stretchColumns") === undefined && given("shrinkColumns") === undefined) return { gives };
    const natural = around(rule.columns, "the widths of the columns by their content");
    if (!Array.isArray(natural)) throw new Missing(`${rule.columns} is not a list of widths`);
    const room = numberOf(around(rule.width, "the width of the table"), rule.width);
    const widths = natural.map((width, column) => (hidden.includes(column) ? 0 : numberOf(width, rule.columns)));
    const change = select("widths", { widths, room });
    const shared = select("widths", { widths, room, columns: columns(given(change)) ?? [] });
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
    const list = children.map((child) => {
      const observe = (key) => {
        const value = child[key] ?? 0;
        return typeof value === "object" ? value.value : value;
      };
      return { column: child.column, row: child.row, left: observe("left"), right: observe("right"), top: observe("top"), bottom: observe("bottom") };
    });
    const rows = select("margins", list);
    return { gives: rows.flatMap((row, i) => Object.entries(row).map(([side, value]) => like(rule.gives + side, value, { ...dp, on: "child-" + (i + 1) }))) };
  },

  /** The lines of a grid with weights, or without a fixed order: the places of its children. */
  gridLines({ rule, read, facts, around, like }) {
    const axis = AXES[rule.axis];
    const children = around(rule.children, "the places and sizes of the children");
    const own = (index) => facts.findLast(({ path, on }) => path.endsWith(axis.weight) && on === `child-${index + 1}`)?.value;
    const list = children.map((child, index) => ({ from: child[axis.at], span: child[axis.span] ?? 1, size: numberOf(child[axis.size], axis.size), weight: own(index) ?? 0 }));
    const isOrdered = read.findLast(({ path }) => nameOf({ path }) === axis.order)?.value !== false;
    const room = list.some(({ weight }) => weight > 0) ? numberOf(around(rule.room, "the room for the grid"), rule.room) : 0;
    const places = select("grid", { children: list, ordered: isOrdered, room });
    if (!places || !places.length) throw new RangeError("Invalid array length");
    return {
      gives: places.flatMap(({ place, extent }, index) => [
        like(rule.gives + "." + axis.place, place, { ...dp, on: "child-" + (index + 1) }),
        like(rule.gives + "." + axis.extent, extent, { ...dp, on: "child-" + (index + 1) }),
      ]),
    };
  },

  /** A row whose weights are parts of a given sum leaves the rest of its room empty. */
  weightSum({ rule, given, facts }) {
    const whole = numberOf(given("weightSum"), "weightSum");
    const weights = facts.filter(({ path }) => path === rule.weight);
    const { shares } = select("weights", { whole, weights: weights.map((fact) => Number(fact.value)) });
    if (!shares) return {};
    const byFact = new Map(weights.map((fact, i) => [fact, shares[i] ?? NaN]));
    return { change: (fact) => byFact.has(fact) ? modelFact((path, value, more) => ({ ...fact, unit: undefined, ...more, path, value }), "grow", plainNumber(byFact.get(fact))) : fact };
  },

  /** Every child with a weight is at least as long as the longest child. */
  largestChild({ rule, given, facts, around, like }) {
    if (given("measureWithLargestChild") !== true) return {};
    const orientation = facts.findLast(({ path }) => path === rule.orientation)?.value ?? "horizontal";
    const weights = facts.filter(({ path }) => path === rule.weight);
    const { side, ids } = select("largest", { orientation, weights: weights.map((f) => Number(f.value)) });
    const longest = numberOf(around(rule.child, "the size of the longest child")?.[side], side);
    const weighted = ids.map((i) => weights[i]);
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
    const gravity = String(near("gravity") ?? "");
    const [room, content] = [rule.room, rule.content].map((name) => around(name, "the size of the group and of its content"));
    const sizes = { room: {}, content: {} };
    for (const key of ["width", "height"]) {
      sizes.room[key] = numberOf(room?.[key], key);
      sizes.content[key] = numberOf(content?.[key], key);
    }
    const moves = select("gravity", { gravity, ...sizes });
    return {
      gives: Object.entries(moves).map(([side, amount]) => like(rule.gives[side], amount, { ...dp, on: "otherChildren" })),
      change: (fact) => (fact.path === rule.gravity ? { ...fact, dropped: true } : fact),
    };
  },

  /** A child next to a sibling that is gone keeps to the edge of the parent instead. */
  goneSibling({ rule, given, facts, around, like }) {
    if (given("layout_alignWithParentIfMissing") !== true) return {};
    const candidates = select("edges", facts.map((fact) => fact.path));
    const replaced = candidates.filter(({ at }) => {
      const id = facts[at].value?.id;
      return id && around(`${rule.visibility}@${id}`, `whether the view ${id} is gone`) === "gone";
    });
    return {
      gives: replaced.map(({ edge }) => like(rule.gives + edge, true)),
      change: (fact) => (replaced.some(({ at }) => facts[at] === fact) ? { ...fact, dropped: true } : fact),
    };
  },
};
