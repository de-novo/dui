// Strokes of SwiftUI shapes that take their paint or their outline from what is around them
// (measured with ImageRenderer, macOS 26.5: the pictures of each pair below are the same).
//
// - `stroke(lineWidth:)` is a shape of its own. It shows the foreground style, or the paint of a
//   `fill` that follows, just as `stroke(_:lineWidth:)` shows the paint it is given.
// - `strokeBorder` insets the shape by half the width and strokes that. A plain line is the ring
//   between the shape and its inset by the whole width; dashes and other joins need the outline,
//   and so the size of the box.
import { Missing } from "./missing-fact.mjs";

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const wordOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
/** The paint that the view inherits. */
const FOREGROUND = { value: "currentcolor" };

/** How a stroke is drawn, from the arguments of its call without its shape and paint. */
function strokeOf({ style, lineWidth, antialiased }) {
  const given = isObject(style?.value) ? (style.value.args ?? style.value) : { lineWidth };
  const width = given.lineWidth ?? { value: 1, unit: "dp" };
  if (width.unit !== "dp" || !(width.value > 0)) throw new Missing("The width of the stroke is not known");
  const isPlain = !given.dash?.value?.length && ["miter", undefined].includes(wordOf(given.lineJoin?.value)) && antialiased?.value !== false;
  const call = Object.entries({ style, lineWidth, antialiased }).filter(([, arg]) => arg !== undefined);
  return { width, isPlain, call: Object.fromEntries(call) };
}

export const appleStrokeRules = {
  /** The outline of a stroke as a shape, with the paint of the view. */
  strokedShape({ rule, read: [{ value }], near, take, like }) {
    const { call } = strokeOf(isObject(value) ? value : {});
    const fill = near(rule.fill);
    if (fill?.style) throw new Missing("The fill style of a stroked outline is not modeled");
    if (fill) take(rule.fill);
    return { gives: [like(rule.gives, { ...call, content: fill?.content ?? FOREGROUND })] };
  },

  /** A stroke that stays inside the shape. */
  strokeInside({ rule, read: [{ value }], near, around, like }) {
    const { self, content = FOREGROUND, ...more } = isObject(value) ? value : {};
    const { width: lineWidth, isPlain, call } = strokeOf(more);
    if (isPlain) return { gives: [like(rule.plain, { self, lineWidth, content })] };
    if (near(rule.fill)) throw new Missing("The stroke lies inside the filled shape, so it needs a node of its own");
    const { width, height } = around(rule.size, "the size of the shape's box");
    if (![width, height].every(Number.isFinite)) throw new Missing("The box of the shape has no width and height");
    const inner = { api: rule.inset, args: { self, amount: { value: lineWidth.value / 2, unit: "dp" } } };
    const rect = Object.fromEntries(Object.entries({ x: 0, y: 0, width, height }).map(([name, length]) => [name, { value: length, unit: "dp" }]));
    return { gives: [like(rule.path, { self: { value: inner }, rect: { value: rect } }), like(rule.gives, { ...call, content })] };
  },
};
