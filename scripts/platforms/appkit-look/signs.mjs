// The caution sign of an alert, drawn from plain geometry: a triangle with round corners inside
// a rim of one width, a bar with round ends that narrows downwards, and a dot. Their sizes, the
// colors at the top and the bottom and the shadow were read from the 2x picture of a critical
// alert; the artwork of the system is not copied. Lengths are points in the 64-point square of
// the sign.
import { round } from "../../../target/look-tools/look-facts.cjs";

const SIDE = 64;
const MIDDLE = SIDE / 2;

/// Where the two sides would meet, how far each goes out for a point down, the base and the
/// radius of the corners.
const SIGN = { top: 4.2, slope: 0.571, base: 55.5, corner: 4.5 };
const RIM = 3.05;
const BAR = { top: 20.2, bottom: 39.4, wide: 2.5, narrow: 2 };
const DOT = { y: 45.6, radius: 2.85 };
const SHADOW = { color: "#0000004a", blur: 0.74, offsetX: 0, offsetY: 1 };
const MARK_SHADOW = { ...SHADOW, blur: 0.5 };

const TURN = Math.PI / 2;
const precise = (angle) => Math.round(angle * 1e4) / 1e4;
const close = { kind: "close" };
/// Clockwise around a point, between two angles from the direction to the right. A line joins
/// it with what comes before.
const arc = (x, y, radius, start, end) => ({ kind: "arc", cx: round(x), cy: round(y), rx: round(radius), ry: round(radius), rotation: 0, start: precise(start), end: precise(end), counterclockwise: false });

/// The triangle, `rim` points larger on every side. Each corner turns from one side's upright
/// to the next one's.
function triangle(rim) {
  const half = Math.atan(SIGN.slope);
  const [corner, base, top] = [SIGN.corner + rim, SIGN.base + rim, SIGN.top - rim / Math.sin(half)];
  const foot = SIGN.slope * (base - corner - top) - corner / Math.cos(half);
  return [
    arc(MIDDLE, top + corner / Math.sin(half), corner, -2 * TURN + half, -half),
    arc(MIDDLE + foot, base - corner, corner, -half, TURN),
    arc(MIDDLE - foot, base - corner, corner, TURN, 2 * TURN + half),
    close,
  ];
}

const bar = [arc(MIDDLE, BAR.top + BAR.wide, BAR.wide, -2 * TURN, 0), arc(MIDDLE, BAR.bottom - BAR.narrow, BAR.narrow, 0, 2 * TURN), close];
const dot = [{ kind: "move", x: MIDDLE + DOT.radius, y: DOT.y }, arc(MIDDLE, DOT.y, DOT.radius, 0, 4 * TURN), close];

/// A shape filled from one color at the height `from` to another at the height `to`.
const filled = (segments, [from, first], [to, last], shadow) => ({
  op: "fill",
  path: { segments },
  fillRule: "nonzero",
  paint: {
    source: { kind: "linearGradient", x0: 0, y0: from, x1: 0, y1: to, stops: [{ offset: 0, color: first }, { offset: 1, color: last }] },
    opacity: 1,
    blend: "source-over",
    ...(shadow ? { shadow } : {}),
  },
});

/// The sign, behind the small icon of the application.
export const caution = {
  name: "caution",
  source: "drawn",
  only: ["variant:critical"],
  style: { position: "absolute", left: 0, top: 0, square: SIDE },
  drawing: {
    source: "core-graphics",
    width: SIDE,
    height: SIDE,
    commands: [
      filled(triangle(RIM), [6, "#fdfdfd"], [54, "#e7e7e7"], SHADOW),
      filled(triangle(0), [9.3, "#fde441"], [54.5, "#e2ab03"]),
      filled(bar, [36, "#f4f4f4"], [39.4, "#dcd8c4"], MARK_SHADOW),
      filled(dot, [44, "#f8f8f8"], [48.5, "#d0cab0"], MARK_SHADOW),
    ],
  },
};
