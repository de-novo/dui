// Where an Android drawable paints inside the box of its view, as a `boxShape`: the part an
// `<inset>` leaves, and the ring a `<shape android:shape="ring">` draws.
//
// - `InsetDrawable` gives its child the bounds less the insets. A fraction counts from the
//   side it runs along.
//   https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/graphics/java/android/graphics/drawable/InsetDrawable.java
// - `GradientDrawable` draws a ring in the middle of its bounds. Without an inner radius or a
//   thickness they are the width over 3 and over 9, or over the given ratios. A ring follows
//   the drawable's level (0 of 10000 unless a view sets it) unless `useLevel` is false: it
//   starts at three o'clock and runs clockwise. The bounds first lose half the stroke width.
//   https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/graphics/java/android/graphics/drawable/GradientDrawable.java
import { hasOnly } from "./native-shapes.mjs";

const round = (n) => Number(n.toFixed(6));
const SIDES = ["Left", "Top", "Right", "Bottom"];
const isInset = (arg) =>
  hasOnly(arg, ["value", "unit"]) &&
  Number.isFinite(arg.value) &&
  ["dp", "px", "percent"].includes(arg.unit);

/** A length of several units: equal units add up, and one term is a plain length. */
export function sumOf(...terms) {
  const units = new Map();
  for (const { value, unit } of terms) units.set(unit, (units.get(unit) ?? 0) + value);
  const left = [...units]
    .map(([unit, value]) => ({ value: round(value), unit }))
    .filter(({ value }) => value !== 0);
  if (left.length > 1) return { sum: left };
  return left[0] ?? { value: 0, unit: "px" };
}
const termsOf = (length) => length.sum ?? [length];
const times = (length, factor) =>
  sumOf(...termsOf(length).map(({ value, unit }) => ({ value: value * factor, unit })));
const plus = (...lengths) => sumOf(...lengths.flatMap(termsOf));
const HALF = { value: 50, unit: "percent" };
const FULL = { value: 100, unit: "percent" };

/**
 * The drawable inside its `<inset>` elements, with the insets of all four sides as terms.
 * `undefined` when an inset is unknown, or a fraction counts from bounds already inset.
 */
export function unwrapInsets(value) {
  let insets;
  for (let depth = 0; value?.drawable === "inset"; depth++) {
    if (depth > 8 || !hasOnly(value, ["drawable", "child", "inset", ...SIDES.map((s) => "inset" + s)]))
      return;
    const { inset = { value: 0, unit: "px" } } = value;
    const own = SIDES.map((side) => value["inset" + side] ?? inset);
    if (!own.every(isInset) || value.child === undefined) return;
    if (insets && own.some(({ value, unit }) => unit === "percent" && value !== 0)) return;
    insets = own.map((side, k) => (insets ? plus(insets[k], side) : sumOf(side)));
    value = value.child;
  }
  return { value, insets };
}

const clip = (shape) => ({ kind: "clipShape", clips: [{ referenceBox: "borderBox", shape }] });

/** The rectangle the insets leave, with the radii of its corners. */
export function insetBox([left, top, right, bottom], corners) {
  const both = (radius) => ({ x: radius, y: radius });
  const round =
    corners && Object.fromEntries(Object.entries(corners).map(([name, r]) => [name, both(r)]));
  return clip({ inset: { top, right, bottom, left, ...(round ? { round } : {}) } });
}

const middle = (before, after) => {
  const offset = plus(times(before, 0.5), times(after, -0.5));
  return { alignment: 0.5, ...(offset.value === 0 ? {} : { offset }) };
};

/** The ellipse that fills what the insets leave. */
export function insetOval([left, top, right, bottom]) {
  const radius = (before, after) => plus(HALF, times(before, -0.5), times(after, -0.5));
  return clip({
    ellipse: {
      radiusX: radius(left, right),
      radiusY: radius(top, bottom),
      center: { x: middle(left, right), y: middle(top, bottom) },
    },
  });
}

/** One fill layer over what the insets leave instead of over the whole box. */
export function insetLayer(layer, [left, top, right, bottom]) {
  const extent = (before, after) => plus(FULL, times(before, -1), times(after, -1));
  return {
    ...layer,
    size: { kind: "explicit", width: extent(left, right), height: extent(top, bottom) },
    position: { x: { alignment: 0, offset: left }, y: { alignment: 0, offset: top } },
    repeat: { x: "noRepeat", y: "noRepeat" },
  };
}

// ---- Rings ----

const isLength = (arg) =>
  hasOnly(arg, ["value", "unit"]) &&
  Number.isFinite(arg.value) &&
  arg.value >= 0 &&
  ["dp", "px"].includes(arg.unit);
const isRatio = (n) => Number.isFinite(n) && n > 0;

/** The members of a ring `<shape>`, or `undefined` when one of them is unknown. */
export function ringOf({ innerRadius, innerRadiusRatio = 3, thickness, thicknessRatio = 9, useLevel = true, level = 0 }) {
  if (![innerRadius, thickness].every((arg) => arg === undefined || isLength(arg))) return;
  if (!isRatio(innerRadiusRatio) || !isRatio(thicknessRatio)) return;
  if (typeof useLevel !== "boolean" || !(level >= 0 && level <= 10000)) return;
  return {
    inner: innerRadius ?? { ratio: innerRadiusRatio },
    thickness: thickness ?? { ratio: thicknessRatio },
    turn: useLevel ? level / 10000 : 1,
  };
}

/**
 * The inner and outer radius of a ring. A ratio counts from the width of the drawable, so
 * it needs that width as a length; a ring without ratios needs none.
 */
export function ringRadii({ inner, thickness }, { width, insets, stroke }) {
  const own = insets ? [insets[0], insets[2]] : [];
  const room = () => {
    if (!width) return;
    // A fraction of the width is a length of its own here.
    const lost = own.flatMap(termsOf).map(({ value, unit }) =>
      unit === "percent" ? { value: (width.value * value) / 100, unit: width.unit } : { value, unit },
    );
    const left = plus(width, ...lost.map((l) => times(l, -1)), ...(stroke ? [times(stroke, -1)] : []));
    return left.sum || !(left.value > 0) ? undefined : left;
  };
  const resolve = (part) => {
    if (part.ratio === undefined) return part;
    const from = room();
    return from && times(from, 1 / part.ratio);
  };
  const [from, wide] = [resolve(inner), resolve(thickness)];
  if (!from || !wide) return;
  const outer = plus(from, wide);
  return outer.sum ? undefined : { inner: from, outer };
}

/** A ring, or the part of it that `turn` leaves, as a path around the middle of the bounds. */
export function ringShape({ inner, outer }, turn, insets) {
  const zero = { value: 0, unit: "px" };
  const [left, top, right, bottom] = insets ?? [zero, zero, zero, zero];
  const centre = [
    plus(HALF, times(left, 0.5), times(right, -0.5)),
    plus(HALF, times(top, 0.5), times(bottom, -0.5)),
  ];
  const at = (radius, angle) => ({
    x: plus(centre[0], times(radius, Math.cos(angle))),
    y: plus(centre[1], times(radius, Math.sin(angle))),
  });
  const arc = (radius, angle, largeArc, sweep) => ({
    kind: "arc", rx: radius, ry: radius, rotation: 0, largeArc, sweep, ...at(radius, angle),
  });
  const close = { kind: "close" };
  if (turn < 1) {
    const end = turn * 2 * Math.PI;
    return clip({
      boxPath: {
        segments: [
          { kind: "move", ...at(inner, 0) },
          { kind: "line", ...at(outer, 0) },
          arc(outer, end, turn > 0.5, true),
          { kind: "line", ...at(inner, end) },
          arc(inner, 0, turn > 0.5, false),
          close,
        ],
      },
    });
  }
  const circle = (radius) => [
    { kind: "move", ...at(radius, 0) },
    arc(radius, Math.PI, false, true),
    arc(radius, 0, false, true),
    close,
  ];
  const segments = [...circle(outer), ...(inner.value > 0 ? circle(inner) : [])];
  return clip({ boxPath: { segments, fillRule: "evenodd" } });
}

/**
 * The radii of a whole ring with its stroke, which is centred on both edges. The stroke is
 * then a band along the inside of the shape.
 */
export function strokedRadii({ inner, outer }, width) {
  const half = times(width, 0.5);
  const radii = { inner: plus(inner, times(half, -1)), outer: plus(outer, half) };
  if (Object.values(radii).some((radius) => radius.sum) || radii.inner.value < 0) return;
  return radii;
}
