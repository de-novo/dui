// Values that a view gets from what its caller or its window hands over: the box that a popover
// points at, the least scale of a text drawn by hand, the way out of the corners of a window, and
// the size of an attachment in its line. Measured on macOS 26.5: a drawn text shrinks only to stay in the
// height of its rectangle, and the drawing context then holds the scale that it took.
import { clearOf } from "./prepared-values.mjs";
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const length = (value) => ({ kind: "length", value, unit: "dp" });

export const appleAnchorRules = {
  /** The box in a view beside which the popover stands. The view's y axis runs up unless it is
   * flipped, and an empty box stands for the whole view. */
  pointedRect({ rule, read, around, like }) {
    const { x, y, width, height } = read.at(-1).value?.value ?? read.at(-1).value ?? {};
    const [left, up, wide, high] = [x, y, width, height].map((value) => numberOf(value, rule.what));
    const isWhole = !wide || !high;
    const bounds = around(rule.bounds, "the size of the view that the popover points at");
    const top = around(rule.flipped, "which way the y axis of that view runs") === true ? up : numberOf(bounds.height, rule.bounds) - up - high;
    const box = isWhole ? { left: 0, top: 0, width: bounds.width, height: bounds.height } : { left, top, width: wide, height: high };
    const values = { position: { kind: "keyword", value: "absolute" }, ...Object.fromEntries(Object.entries(box).map(([side, value]) => [side, length(value)])) };
    return { gives: Object.entries(values).map(([property, value]) => like("model", undefined, { on: rule.on, model: { property, value } })) };
  },

  /** The font size of a text that the drawing context may shrink. */
  shrunkText({ rule, read, around, like }) {
    const least = numberOf(read.at(-1).value?.value ?? read.at(-1).value, rule.what);
    // Without a least scale the context shrinks nothing.
    if (!least) return {};
    const scale = numberOf(around(rule.scale, "the scale that the text took in its rectangle"), rule.scale);
    const size = numberOf(around(rule.size, "the size of the font"), rule.size);
    if (scale < least && least <= 1) throw new Missing("The scale is below the least one");
    return { gives: [like("model", undefined, { model: { property: "fontSize", value: length(size * scale) } })] };
  },

  /** A view that keeps clear of the corners of its window: with `sizeToFit` it gives the room up,
   * otherwise it moves whole, at the leading and the top side first. */
  cornerOffset({ rule, read, around, like }) {
    const { _: edges, sizeToFit = false } = read.at(-1).value ?? {};
    const room = clearOf(around(rule.corners, "how far the corners of the window reach into the view"), edges);
    if (!room) throw new Missing("The corners of the window or the edges are not known");
    const dp = (value) => ({ value, unit: "dp" });
    if ((sizeToFit?.value ?? sizeToFit) === true)
      return { gives: [like(rule.fits, { insets: { value: Object.fromEntries(Object.entries(room).map(([side, value]) => [side, dp(value)])) } })] };
    const isTurned = around.ifGiven(rule.direction) === "rightToLeft";
    const across = room.leading || -room.trailing;
    return { gives: [like(rule.moves, { x: dp(isTurned ? -across : across), y: dp(room.top || -room.bottom) })] };
  },

  /** An attachment cell that is wider than its line: the layout manager may shrink it to the line,
   * in both directions or across only, and never makes one larger. */
  scaledCell({ rule, read, around, like }) {
    const scaling = String(read.at(-1).value?.value ?? read.at(-1).value).split(".").at(-1);
    const shrinks = rule.shrinks[scaling];
    if (shrinks === null) return {};
    const cell = around(rule.cell, "the size of the attachment");
    if (shrinks === undefined) throw new Missing(`The scaling ${scaling} is not known`);
    const padding = around.ifGiven(rule.padding) ?? rule.usualPadding;
    const share = Math.min(1, (numberOf(around(rule.room, "the width of the text container")?.width, rule.room) - 2 * padding) / numberOf(cell.width, rule.cell));
    const sizes = { width: cell.width * share, height: cell.height * (shrinks === "both" ? share : 1) };
    return { gives: Object.entries(sizes).map(([property, value]) => like("model", undefined, { model: { property, value: length(value) } })) };
  },
};
