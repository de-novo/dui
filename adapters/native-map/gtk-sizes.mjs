// Properties of GTK widgets that ask for a size by something else: characters of the font,
// the other widgets of a group, the children that are not shown, or the room in a line.
// The caller gives natural sizes and the metrics of the font; the rules calculate as the
// documentation of each class says.
//
// Facts: https://docs.gtk.org/gtk4/class.Label.html (text layout), class.Inscription.html,
// class.SizeGroup.html, class.Stack.html, class.ScrolledWindow.html, class.FlowBox.html,
// class.GridView.html, class.CenterBox.html, class.Paned.html, class.Overlay.html.
import { Missing } from "./missing-fact.mts";
import { numberOf } from "./scroll-facts.mts";
import { measured as resolveSize } from "./gtk-places.mjs";
import { place } from "./observations.mts";

const select = (gtk, input) => place({ gtk }, input);
/** Lengths of GTK are application pixels. */
const dp = { unit: "dp" };
const nameOf = ({ path }) => path.split(".").at(-1);
/** A value of an enumeration without the name of the enumeration: `GTK_ALIGN_FILL` is `fill`. */
export const gtkWord = (value, prefix) => select("measure", { op: "word", value: String(value ?? ""), prefix });
const SIDES = { width: "columns", height: "rows" };

/** The sizes that the caller gives for some widgets, `[{ width, height }]`. */
function sizesOf(value, name) {
  if (!Array.isArray(value) || !value.length) throw new Missing(`${name} is not a list of sizes`);
  return value;
}
// Coerce before JSON can collapse undefined, NaN and infinities to null.
// These rules use Math.max semantics. Groups and cells require finite numbers instead.
function measurement(value) {
  const number = +value;
  if (Object.is(number, -0)) return "-0";
  return Number.isFinite(number) ? number : String(number);
}

function readWidth(value) {
  if (value?.error) throw new Missing(value.error);
  return value;
}

// Only the host knows whether + on an SDK value adds or concatenates.
function measuredColumns(room, widths, gap) {
  if (typeof gap === "number") return { room, widths: Array.from(widths, measurement), gap: measurement(gap) };
  const span = room + gap;
  const widest = Number(select("column", Array.from(widths, measurement)));
  return { room, span: measurement(span), pitch: measurement(widest + gap) };
}

// Coerce SDK scalars before transfer, keeping absent limits distinct from zero.
const limit = (value) => value == null ? undefined : measurement(value);
function widths(tools, input) {
  const rows = resolveSize("measure", tools, { ...input, align: String(tools.near(tools.rule.align) ?? "fill") });
  return { gives: rows.map(({ path, value }) => tools.like(path, value, dp)) };
}

function height(tools, input) {
  const value = resolveSize("measure", tools, input);
  return value === null ? {} : { gives: [tools.like(tools.rule.gives, value, dp)] };
}

export const gtkSizeRules = {
  characters(tools) {
    const { rule, given, near, around } = tools;
    const one = numberOf(around(rule.character, "the width of a character of the font"), rule.character);
    return widths(tools, {
      width: limit(given("width-chars")), min: limit(given("min-chars")),
      max: limit(given("max-width-chars")), natural: limit(given("nat-chars")),
      one, ellipsis: gtkWord(near("ellipsize"), ""),
    });
  },

  lines(tools) {
    const { given } = tools;
    return height(tools, { single: given("single-line-mode"), min: Number(given("min-lines") ?? 0), natural: Number(given("nat-lines") ?? 0) });
  },

  lineFactor(tools) {
    return height(tools, { factor: tools.given("line-height") });
  },

  /** All widgets of a group ask for the size of the largest; a stack does for its pages, and
   * a cell view for the rows of its model. */
  sameSize({ rule, read, given, around, like }) {
    const name = nameOf(read[0]);
    const mode = gtkWord(given("mode"), "size-group");
    if (rule.sides && given(name) !== true) return {};
    const input = { sides: rule.sides, mode };
    if (!select("group", input)) return {};
    const sizes = sizesOf(around(rule.widgets, "the natural sizes of the widgets that share it"), rule.widgets);
    const on = (index) => (rule.each ? { ...dp, on: `${rule.each}-${index + 1}` } : dp);
    const largest = select("group", { ...input, sizes });
    const targets = rule.each ? sizes.map((_, index) => index) : [0];
    return { gives: targets.flatMap((index) => Object.entries(largest).map(([side, value]) => like(rule.gives[side], readWidth(value), on(index)))) };
  },

  /** The widths of the cells that a shared context lines up. */
  sharedCells({ rule, around, like }) {
    const views = sizesOf(around(rule.views, "the widths of the cells of every view of the context"), rule.views);
    const rows = views.map((row) => Array.isArray(row) ? row.map((value) => typeof value === "number" && !Number.isFinite(value) ? String(value) : value) : null);
    const cells = select("cells", { views: rows, name: rule.views });
    return { gives: cells.map((width, cell) => like(rule.gives, readWidth(width), { ...dp, on: `cell-${cell + 1}` })) };
  },

  /** A scrolled window as large as its content, within its limits, or without regard to it. */
  contentSize(tools) {
    const { rule: { side }, given, near } = tools;
    const edge = (name) => limit(near(name) ?? given(name));
    return height(tools, { least: edge(`min-content-${side}`), most: edge(`max-content-${side}`), propagate: given(`propagate-natural-${side}`) });
  },

  /** How many columns fit: as many of the widest child as the room holds, within the limits. */
  fittingColumns({ rule, given, near, around, like }) {
    const own = given("columns");
    const columns = (count) => {
      const { display, columns } = select("measure", { op: "tracks" });
      columns.value.tracks = Array(count).fill(columns.value.tracks[0]);
      return { gives: [display, columns].map((model) => like(rule.gives, undefined, { model })) };
    };
    if (own > 0) return columns(own);
    const [least, most] = rule.limits.map((name) => given(name) ?? near(name));
    const input = { least: measurement(least ?? 1), most: measurement(most ?? rule.usual ?? Infinity) };
    const fixed = select("columns", input);
    if (fixed !== null) return columns(Number(fixed));
    const room = numberOf(around(rule.room, "the width of the box"), rule.room);
    const widths = around(rule.children, "the natural widths of the children");
    if (!Array.isArray(widths) || !widths.length) throw new Missing(`${rule.children} is not a list of widths`);
    // FlowBox compares the original values, including object identity, before reading the gap.
    if (given("homogeneous") !== true && rule.even && new Set(widths).size !== 1)
      throw new Missing("Children of different widths make columns whose widths the documentation does not say");
    const measured = measuredColumns(room, widths, near(rule.gap) ?? 0);
    return columns(Number(select("columns", { ...input, ...measured })));
  },

  /** Which of three children gives way when a center box has no room for all. */
  givesWay({ rule, given, around, like }) {
    const parts = ["start", "center", "end"].map((name) => around(rule.children, "the least and natural widths of the three children")?.[name] ?? { least: 0, natural: 0 });
    const room = numberOf(around(rule.room, "the width of the box"), rule.room);
    const widths = select("center", { parts, room, centerFirst: given("shrink-center-last") === false });
    if (widths === null) return {};
    return { gives: ["start", "center", "end"].map((on, index) => like(rule.gives, widths[index], { ...dp, on })) };
  },

  /** The divider of a paned widget after a change of its width. */
  panedChange({ rule, given, near, take, around, like }) {
    const [start, end] = ["resize-start-child", "resize-end-child"].map((name) => given(name) ?? true);
    const position = near("position");
    if (position === undefined) throw new Missing("The facts do not include the position of the divider");
    const [before, now] = [rule.before, rule.now].map((name) => numberOf(around(name, "the width of the widget now and before the change"), name));
    const same = start === end;
    const input = end || (same && before !== now) ? {} : typeof position === "number" ? { position: measurement(position) } : { sum: measurement(position + now) };
    const at = select("pane", { before, now, ...input, same, end: !!end });
    take("position");
    return { gives: [like(rule.gives, at === null ? position : Number(at), dp)] };
  },

  /** An overlay child that is cut at the edges of the overlay. */
  clippedInParent({ rule, given, around, like }) {
    if (given("clip-overlay") !== true) return {};
    const parent = around(rule.parent, "the size of the overlay");
    const child = around(rule.child, "the place of the child in the overlay");
    const value = select("clip", { parent, child });
    return { gives: [like(rule.gives, undefined, { model: { property: "clipShape", value } })] };
  },

  /** An overlay child that also makes room in the overlay. */
  measuredOverlay({ rule, given, around, like }) {
    if (given("measure") !== true) return {};
    const size = around(rule.child, "the natural size of the child");
    return { gives: Object.keys(SIDES).map((side) => like(rule.gives[side], numberOf(size?.[side], side), { ...dp, on: "overlay" })) };
  },

  /** The ratio of a frame that obeys its child. */
  childRatio({ rule, given, near, take, around, like }) {
    const own = near("ratio");
    if (own !== undefined) take("ratio");
    let model;
    if (given("obey-child") === true) {
      const { width, height } = around(rule.child, "the natural size of the child") ?? {};
      model = select("childRatio", { width: numberOf(width, "width"), height: numberOf(height, "height") });
    } else {
      if (own === undefined) return {};
      model = select("childRatio", { own: measurement(own) });
    }
    // The wire preserves non-finite measurements as text until decoding.
    if (typeof model.value.value === "string") model.value.value = Number(model.value.value);
    return { gives: [like("model", undefined, { on: "child", model })] };
  },

  /** A column of a tree view as wide as its rows, or as fixed. */
  columnWidth({ rule, given, near, around, like }) {
    const fixed = near("fixed-width") ?? -1;
    const name = select("measure", { op: rule.by, rule, mode: String(given("sizing") ?? ""), present: !(fixed < 0) });
    if (name === null) return { gives: [like(rule.gives, fixed, dp)] };
    const widths = around(name, "the widths of the cells of the column");
    if (!Array.isArray(widths) || !widths.length) throw new Missing(`${name} is not a list of widths`);
    return { gives: [like(rule.gives, Number(select("column", Array.from(widths, measurement))), dp)] };
  },

  /** A cell whose text wraps at a width of its own. */
  cellWrap({ rule, read, given, around, like }) {
    const width = given("wrap-width") ?? -1;
    const mode = select("measure", { op: rule.by, width: measurement(width), present: read.some((fact) => nameOf(fact) === "wrap-width"), mode: String(given("wrap-mode") ?? "char") });
    if (mode === null) return {};
    const cell = numberOf(around(rule.cell, "the width of the cell"), rule.cell);
    return { gives: [like(rule.gives.wrap, true), like(rule.gives.mode, mode), like(rule.gives.width, select("wrap", { width: Number(width), cell }) ?? NaN, dp)] };
  },

  /** The natural width of a label that does not wrap for it. */
  naturalWrap(tools) {
    return widths(tools, { mode: String(tools.given("natural-wrap-mode") ?? "") });
  },
};
