// Strokes of SwiftUI shapes that take their paint or their outline from what is around them
// (measured with ImageRenderer, macOS 26.5: the pictures of each pair below are the same).
//
// - `stroke(lineWidth:)` is a shape of its own. It shows the foreground style, or the paint of a
//   `fill` that follows, just as `stroke(_:lineWidth:)` shows the paint it is given.
// - `strokeBorder` insets the shape by half the width and strokes that. A plain line is the ring
//   between the shape and its inset by the whole width; dashes and other joins need the outline,
//   and so the size of the box.
import { plan } from "./appearance.mjs";

const FOREGROUND = { value: "currentcolor" };

// Keep the original shape, paint and SDK argument handles on the host.
const stroke = (action) => (context) => {
  const { rule, read, near, take, like } = context;
  const { self, content = FOREGROUND, style, lineWidth, antialiased } = read[0].value ?? {};
  const call = Object.fromEntries(Object.entries({ style, lineWidth, antialiased }).filter(([, arg]) => arg !== undefined));
  let fill;
  const out = plan("view", { action, value: call }, { ...context, near: (key) => {
    fill = near(key);
    return fill && { style: !!fill.style };
  } });
  if (out.take) take(rule.fill);
  if (out.paint) return { gives: [like(rule.gives, { ...call, content: fill?.content ?? FOREGROUND })] };
  if (out.width) return { gives: [like(rule.plain, { self, lineWidth: out.width, content })] };
  const inner = { api: rule.inset, args: { self, amount: out.amount } };
  return { gives: [like(rule.path, { self: { value: inner }, rect: out.rect }), like(rule.gives, { ...call, content })] };
};

export const appleStrokeRules = {
  strokedShape: stroke("strokedShape"),
  strokeInside: stroke("strokeInside"),
};
