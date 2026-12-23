// The light along the edge of Apple's glass, as the lit surface of the model. Measured on
// UIKit's and AppKit's glass buttons at two and eight pixels per point: the edge shines where it
// faces the top left or the bottom right corner, by the cosine of its angle to that diagonal,
// and the light fades out within a point. Two opposite lights over a rounded bevel reflect that.

/// How far the bevel reaches into the shape, in points.
const BEVEL = 1.1;
/// Where the hosts read the edge: the middle of the first pixel at two pixels per point, on a
/// side that faces up.
const READ_AT = 0.25;

/// The share of the light that is left there: a side is turned 45 degrees from the light.
const SHARE_READ = Math.SQRT1_2 * Math.cos((READ_AT / BEVEL) * (Math.PI / 2));

const channels = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const byte = (value) => Math.round(Math.min(255, Math.max(0, value))).toString(16).padStart(2, "0");

/// The color where the edge faces the light, from the one read on a side and the fill.
export function brightest(edge, fill) {
  const [seen, under] = [channels(edge), channels(fill)];
  return `#${seen.map((value, at) => byte(under[at] + (value - under[at]) / SHARE_READ)).join("")}`;
}

/// The lights and the bevel, the same for all glass.
export const EDGE_LIGHT = {
  surfaceLighting: '"distant -1 -1 0 color #ffffff intensity 1, distant 1 1 0 color #ffffff intensity 1"',
  surfaceRelief: `"convex 0 ${BEVEL}"`,
};

/// What the edge reflects. `token` names the brightest color; `edge` and `fill` are the colors
/// that were read, light and dark.
export function reflection(facts, token, edge, fill) {
  facts.add(token, { light: brightest(edge.light, fill.light), dark: brightest(edge.dark, fill.dark), source: "measured" });
  return { surfaceReflection: `"diffuse $${token}"` };
}
