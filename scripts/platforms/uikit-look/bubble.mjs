// The bubble of glass in which iOS 26 shows a popover, and a question of SwiftUI, next to the view
// that it belongs to. From the pictures of a simulated iPhone.
import { film } from "./shared.mjs";

/// The continuous corner of the panel, which stays within half a point of the pictures.
export const CORNER = 34;
/// The shadow of a bubble, the same on all its sides: 21 of 255 next to it, 11 at 40 points, 4 at 80.
export const WIDE_SHADOW = "0px 0px 120px 0px #0000002d";
/// The arrow of a bubble: how broad it is where it begins, and how far it stands out.
const BROAD = 27;
export const POINTS = 13;

/// The glass of the panel, from the dimmed page under an alert and the white page under a question.
export const glass = (facts) =>
  film(facts, "alertSurface", [
    { id: "alert", name: "surface", under: ["#cccccc", "#000000"] },
    { id: "confirmation-dialog", name: "surface", under: ["#ffffff", "#ffffff"] },
  ]);

/// The outline of the arrow as steps from its base: how far along the side of the bubble, and how far
/// away from it.
const OUTLINE = [["M", [0, 0]], ["C", [2.6, 0], [3.9, 1.9], [5, 3.3]], ["L", [11.7, 11.9]], ["C", [12.7, 13.2], [14.3, 13.2], [15.3, 11.9]], ["L", [22, 3.3]], ["C", [23.1, 1.9], [24.4, 0], [27, 0]]];
/// Where such a step goes for an arrow on each side of the bubble.
const TURNED = {
  bottom: ([along, away]) => [along, away],
  top: ([along, away]) => [along, POINTS - away],
  right: ([along, away]) => [away, along],
  left: ([along, away]) => [POINTS - away, along],
};
const tidy = (value) => Math.round(value * 100) / 100;

/// The arrow in the middle of one `side` of the bubble, in the color of its glass.
export function pointer(facts, side, color = glass(facts)) {
  const isUpright = ["top", "bottom"].includes(side);
  const [width, height] = isUpright ? [BROAD, POINTS] : [POINTS, BROAD];
  const d = OUTLINE.map(([step, ...points]) => step + points.map((point) => TURNED[side](point).map(tidy).join(" ")).join(" ")).join("");
  const glyph = `bubbleArrow-${side}`;
  if (!facts.glyphs[glyph]) facts.glyph(glyph, { viewBox: `0 0 ${width} ${height}`, d: `${d}Z`, source: "drawn" });
  const opposite = { top: "bottom", bottom: "top", left: "right", right: "left" }[side];
  const middle = isUpright ? { left: "50%", marginStart: -BROAD / 2 } : { top: "50%", marginTop: -BROAD / 2 };
  return { name: "arrow", glyph, style: { position: "absolute", [opposite]: "100%", ...middle, width, height, color } };
}
