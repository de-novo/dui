// Properties of GTK widgets that ask for a size by something else: characters of the font,
// the other widgets of a group, the children that are not shown, or the room in a line.
// The caller gives natural sizes and the metrics of the font; the rules calculate as the
// documentation of each class says.
//
// Facts: https://docs.gtk.org/gtk4/class.Label.html (text layout), class.Inscription.html,
// class.SizeGroup.html, class.Stack.html, class.ScrolledWindow.html, class.FlowBox.html,
// class.GridView.html, class.CenterBox.html, class.Paned.html, class.Overlay.html.
import { Missing } from "./missing-fact.mjs";
import { modelFact, plainNumber } from "./model-facts.mjs";
import { numberOf } from "./scroll-facts.mjs";

const sum = (list) => list.reduce((total, item) => total + item, 0);
/** Lengths of GTK are application pixels. */
const dp = { unit: "dp" };
const nameOf = ({ path }) => path.split(".").at(-1);
/** A value of an enumeration without the name of the enumeration: `GTK_ALIGN_FILL` is `fill`. */
export const gtkWord = (value, prefix) => String(value ?? "").toLowerCase().replaceAll("_", "-").replace(`gtk-${prefix}-`, "");
const SIDES = { width: "columns", height: "rows" };

/** The sizes that the caller gives for some widgets, `[{ width, height }]`. */
function sizesOf(value, name) {
  if (!Array.isArray(value) || !value.length) throw new Missing(`${name} is not a list of sizes`);
  return value;
}
const largest = (sizes, side) => Math.max(...sizes.map((size) => numberOf(size?.[side], side)));

/** A widget as wide as it wants to be, unless it fills the room that its parent gives. */
function wanted({ rule, near, around, like }, size) {
  const align = gtkWord(near(rule.align) ?? "fill", "align");
  if (align !== "fill") return [like(rule.gives.most, size, dp)];
  return [like(rule.gives.least, numberOf(around(rule.given, "the width that the parent gives the widget"), rule.given), dp)];
}

export const gtkSizeRules = {
  /** Widths in characters. A label that wraps or loses its end takes them as limits. */
  characters(tools) {
    const { rule, given, near, around, like } = tools;
    const one = numberOf(around(rule.character, "the width of a character of the font"), rule.character);
    const of = (name) => (given(name) ?? -1) >= 0 ? given(name) : undefined;
    const least = of("width-chars") ?? of("min-chars");
    const most = of("max-width-chars") ?? of("nat-chars");
    if (least === undefined && most === undefined) return {};
    const width = (count) => Math.max(count, rule.fewest ?? 0) * one;
    const cuts = !["", "none"].includes(gtkWord(near("ellipsize"), "").replace("pango-ellipsize-", ""));
    if (cuts) {
      const text = numberOf(around(rule.text, "the width of the text on one line"), rule.text);
      const smaller = Math.min(width(least ?? most), text);
      return { gives: [like(rule.gives.least, smaller, dp)] };
    }
    return {
      gives: [...(least === undefined ? [] : [like(rule.gives.least, width(least), dp)]), ...(most === undefined ? [] : wanted(tools, width(Math.max(most, least ?? 0))))],
    };
  },

  /** Heights in lines, or the one line of a label whose height does not depend on its text. */
  lines({ rule, given, around, like }) {
    if (given("single-line-mode") !== undefined) {
      if (given("single-line-mode") !== true) return {};
      const [up, down] = rule.letter.map((name) => numberOf(around(name, "the ascent and descent of the font"), name));
      return { gives: [like(rule.gives, up + down, dp)] };
    }
    const count = Math.max(given("min-lines") ?? 0, given("nat-lines") ?? 0);
    return count > 0 ? { gives: [like(rule.gives, count * numberOf(around(rule.line, "the line height of the font"), rule.line), dp)] } : {};
  },

  /** A line height that is a factor of the one of the font. */
  lineFactor({ rule, given, around, like }) {
    const factor = numberOf(given("line-height"), "line-height");
    return factor > 0 ? { gives: [like(rule.gives, factor * numberOf(around(rule.line, "the line height of the font"), rule.line), dp)] } : {};
  },

  /** All widgets of a group ask for the size of the largest; a stack does for its pages, and
   * a cell view for the rows of its model. */
  sameSize({ rule, read, given, around, like }) {
    const name = nameOf(read[0]);
    const mode = gtkWord(given("mode"), "size-group");
    const sides = rule.sides ?? { horizontal: ["width"], vertical: ["height"], both: ["width", "height"], none: [] }[mode];
    if (!sides) throw new Missing(`${mode} is no mode of a size group`);
    if (rule.sides && given(name) !== true) return {};
    if (!sides.length) return {};
    const sizes = sizesOf(around(rule.widgets, "the natural sizes of the widgets that share it"), rule.widgets);
    const on = (index) => (rule.each ? { ...dp, on: `${rule.each}-${index + 1}` } : dp);
    const targets = rule.each ? sizes.map((_, index) => index) : [0];
    return { gives: targets.flatMap((index) => sides.map((side) => like(rule.gives[side], largest(sizes, side), on(index)))) };
  },

  /** The widths of the cells that a shared context lines up. */
  sharedCells({ rule, around, like }) {
    const views = sizesOf(around(rule.views, "the widths of the cells of every view of the context"), rule.views);
    const count = Math.max(...views.map((cells) => cells.length));
    return {
      gives: Array.from({ length: count }, (_, cell) => like(rule.gives, Math.max(...views.map((cells) => numberOf(cells[cell] ?? 0, rule.views))), { ...dp, on: `cell-${cell + 1}` })),
    };
  },

  /** A scrolled window as large as its content, within its limits, or without regard to it. */
  contentSize({ rule, given, near, around, like }) {
    const { side } = rule;
    const limit = (name) => ((near(name) ?? given(name) ?? -1) >= 0 ? (near(name) ?? given(name)) : undefined);
    const [least, most] = [limit(`min-content-${side}`), limit(`max-content-${side}`)];
    if (given(`propagate-natural-${side}`) !== true) {
      if (given(`propagate-natural-${side}`) === undefined) throw new Missing(`The limit applies with propagate-natural-${side}, which the facts do not include`);
      return {};
    }
    const content = numberOf(around(rule.content, "the natural size of the content")?.[side], side);
    return { gives: [like(rule.gives, Math.max(Math.min(content, most ?? Infinity), least ?? 0), dp)] };
  },

  /** How many columns fit: as many of the widest child as the room holds, within the limits. */
  fittingColumns({ rule, given, near, around, like }) {
    const own = given("columns");
    const columns = (count) => ({
      gives: [
        like(rule.gives, undefined, { model: { property: "display", value: { kind: "keyword", value: "grid" } } }),
        like(rule.gives, undefined, { model: { property: "gridTemplateColumns", value: { kind: "tracks", tracks: Array(count).fill({ min: { value: 0, unit: "dp" }, max: { fr: 1 } }) } } }),
      ],
    });
    if (own > 0) return columns(own);
    const [least, most] = rule.limits.map((name) => given(name) ?? near(name));
    const floor = Math.max(least ?? 1, 1);
    const ceiling = Math.max(most ?? rule.usual ?? Infinity, floor);
    const count = () => {
      const room = numberOf(around(rule.room, "the width of the box"), rule.room);
      const widths = around(rule.children, "the natural widths of the children");
      if (!Array.isArray(widths) || !widths.length) throw new Missing(`${rule.children} is not a list of widths`);
      const isEven = given("homogeneous") === true || !rule.even || new Set(widths).size === 1;
      if (!isEven) throw new Missing("Children of different widths make columns whose widths the documentation does not say");
      const gap = near(rule.gap) ?? 0;
      return Math.floor((room + gap) / (Math.max(...widths) + gap));
    };
    return columns(floor === ceiling ? floor : Math.min(Math.max(count(), floor), ceiling));
  },

  /** Which of three children gives way when a center box has no room for all. */
  givesWay({ rule, given, around, like }) {
    const parts = ["start", "center", "end"].map((name) => around(rule.children, "the least and natural widths of the three children")?.[name] ?? { least: 0, natural: 0 });
    const room = numberOf(around(rule.room, "the width of the box"), rule.room);
    const widths = parts.map(({ natural }) => numberOf(natural, "natural"));
    let short = sum(widths) - room;
    if (short <= 0) return {};
    const order = given("shrink-center-last") === false ? [[1], [0, 2]] : [[0, 2], [1]];
    for (const group of order) {
      const slack = group.map((index) => widths[index] - numberOf(parts[index].least, "least"));
      const taken = Math.min(short, sum(slack));
      if (taken > 0 && taken < sum(slack) && slack.every((value) => value > 0) && group.length > 1)
        throw new Missing("The documentation does not say how the start and the end share the missing room");
      group.forEach((index, at) => (widths[index] -= taken === sum(slack) ? slack[at] : slack[at] > 0 ? taken : 0));
      short -= taken;
    }
    return { gives: ["start", "center", "end"].map((on, index) => like(rule.gives, widths[index], { ...dp, on })) };
  },

  /** The divider of a paned widget after a change of its width. */
  panedChange({ rule, given, near, take, around, like }) {
    const [start, end] = ["resize-start-child", "resize-end-child"].map((name) => given(name) ?? true);
    const position = near("position");
    if (position === undefined) throw new Missing("The facts do not include the position of the divider");
    const [before, now] = [rule.before, rule.now].map((name) => numberOf(around(name, "the width of the widget now and before the change"), name));
    if (start === end && before !== now) throw new Missing("The documentation does not say how two children share the change");
    take("position");
    return { gives: [like(rule.gives, end ? position : position + now - before, dp)] };
  },

  /** An overlay child that is cut at the edges of the overlay. */
  clippedInParent({ rule, given, around, like }) {
    if (given("clip-overlay") !== true) return {};
    const parent = around(rule.parent, "the size of the overlay");
    const { x, y, width, height } = around(rule.child, "the place of the child in the overlay") ?? {};
    const [right, bottom] = [numberOf(x, "x") + numberOf(width, "width") - numberOf(parent?.width, "width"), numberOf(y, "y") + numberOf(height, "height") - numberOf(parent?.height, "height")];
    const inset = { left: -x, top: -y, right, bottom };
    const dp = (value) => ({ value: Math.max(0, value), unit: "dp" });
    return { gives: [like(rule.gives, undefined, { model: { property: "clipShape", value: { kind: "clipShape", clips: [{ shape: { inset: Object.fromEntries(["top", "right", "bottom", "left"].map((side) => [side, dp(inset[side])])) } }] } } })] };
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
    const gives = (ratio) => ({ gives: [modelFact(like, "aspectRatio", plainNumber(ratio), "child")] });
    if (given("obey-child") !== true) return own === undefined ? {} : gives(own);
    const { width, height } = around(rule.child, "the natural size of the child") ?? {};
    return gives(numberOf(width, "width") / numberOf(height, "height"));
  },

  /** A column of a tree view as wide as its rows, or as fixed. */
  columnWidth({ rule, given, near, around, like }) {
    const sizing = gtkWord(given("sizing"), "tree-view-column");
    const fixed = near("fixed-width") ?? -1;
    if (sizing === "fixed") {
      if (fixed < 0) throw new Missing("The facts do not include the fixed width of the column");
      return { gives: [like(rule.gives, fixed, dp)] };
    }
    const name = rule.rows[sizing];
    if (!name) throw new Missing(`${sizing} is no sizing of a column`);
    const widths = around(name, "the widths of the cells of the column");
    if (!Array.isArray(widths) || !widths.length) throw new Missing(`${name} is not a list of widths`);
    return { gives: [like(rule.gives, Math.max(...widths), dp)] };
  },

  /** A cell whose text wraps at a width of its own. */
  cellWrap({ rule, read, given, around, like }) {
    const width = given("wrap-width") ?? -1;
    if (read.every((fact) => nameOf(fact) !== "wrap-width")) throw new Missing("The wrap mode applies with wrap-width, which the facts do not include");
    if (width < 0) return {};
    const mode = String(given("wrap-mode") ?? "char").toLowerCase().replaceAll("_", "-").replace("pango-wrap-", "");
    const cell = numberOf(around(rule.cell, "the width of the cell"), rule.cell);
    return { gives: [like(rule.gives.wrap, true), like(rule.gives.mode, mode), like(rule.gives.width, Math.max(width, cell), dp)] };
  },

  /** The natural width of a label that does not wrap for it. */
  naturalWrap(tools) {
    const { rule, given, around } = tools;
    const mode = gtkWord(given("natural-wrap-mode"), "natural-wrap");
    if (mode === "inherit") return {};
    return { gives: wanted(tools, numberOf(around(rule.widths[mode] ?? rule.widths.none, `the width of the text with the natural wrap mode ${mode}`), mode)) };
  },
};
