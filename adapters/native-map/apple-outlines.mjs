// The outlines of SwiftUI shapes for a box, as SwiftUI's own `path(in:)` gives them
// (fixtures/native-corners/swiftui-shapes.json, recorded by scripts/platforms/swiftui-shapes.swift).
//
// A shape is one of the value table's `box` and `inscribed` shapes, or an `outline`: a shape
// with one step, such as `inset(by:)` or `scale(_:anchor:)`, two shapes that a step combines, or
// the `path` that the app's own `path(in:)` returned.
//
// - An inset goes into the innermost shape: it shrinks the box and the corner radii by the same
//   length, and the turns and moves around it follow afterwards.
// - A shape with a side that mirrors, at any depth, is mirrored as a whole from right to left.
import { cornerSegments } from "./apple-corners.mjs";
import { cornerRadii, ellipseArc, pathOf, rectSegments, TURN } from "./drawn-shapes.mjs";
import { allBut, sideBySide } from "./outline-areas.mjs";
import { trimSegments } from "./path-geometry.mjs";
import { shares } from "./polygon-shape.mjs";
import { mapped, shifted, turned } from "./outline-moves.mjs";
import { typeOf } from "./value-types.mjs";
import { pathShapeSegments } from "./vector-outline.mjs";

const MIRRORED = { topLeading: "topTrailing", topTrailing: "topLeading", bottomLeading: "bottomTrailing", bottomTrailing: "bottomLeading" };
const CORNERS = ["topLeading", "topTrailing", "bottomTrailing", "bottomLeading"];

const lengthOf = (arg) => (arg?.unit === "dp" && Number.isFinite(arg.value) ? arg.value : undefined);
const numberOf = (arg) => (arg?.unit === undefined && Number.isFinite(arg?.value) ? arg.value : undefined);
/** A scale, which a `CGSize` holds as if it were two lengths. */
const shareOf = (arg) => numberOf(arg) ?? lengthOf(arg);
const all = (...values) => values.every((value) => value !== undefined);
const isKnown = (parts) => parts.length > 0 && parts.every((part) => part.segments.length > 0);

const boxOf = ({ width, height }) => ({ left: 0, top: 0, right: width, bottom: height });
const shrunk = ({ left, top, right, bottom }, by) => ({ left: left + by, top: top + by, right: right - by, bottom: bottom - by });

/** Two lengths that a call takes by themselves or as one `CGSize`. */
const pairOf = (size, x, y) => (size ? [size.value?.width, size.value?.height] : [x, y]);

/** The point of a box at a unit point. */
function anchorIn({ left, top, right, bottom }, anchor) {
  const [x, y] = [numberOf(anchor?.value?.x), numberOf(anchor?.value?.y)];
  return all(x, y) ? { x: left + (right - left) * x, y: top + (bottom - top) * y } : undefined;
}

function ellipse(box) {
  const arc = ellipseArc(box, 0, TURN);
  return pathShapeSegments([{ kind: "move", x: box.right, y: arc.cy }, arc, { kind: "close" }]);
}

/** The circle in the middle of a box, as wide as its smaller side. */
function circle({ left, top, right, bottom }) {
  const [x, y, half] = [(left + right) / 2, (top + bottom) / 2, Math.min(right - left, bottom - top) / 2];
  return ellipse({ left: x - half, top: y - half, right: x + half, bottom: y + half });
}

/** The corner radii of a shape that keeps its box, from the top left one on, clockwise. */
function radiiOf(shape, box) {
  const kind = shape.kind.value;
  if (kind === "capsule") return CORNERS.map(() => Math.min(box.right - box.left, box.bottom - box.top) / 2);
  if (kind === "roundedRectangle") return CORNERS.map(() => lengthOf(shape.cornerRadius));
  if (kind === "unevenRoundedRectangle" && !shape.physical?.value)
    return CORNERS.map((corner) => lengthOf(shape[corner + "Radius"] ?? { value: 0, unit: "dp" }));
}

function basicSegments(shape, whole, inset) {
  const box = shrunk(whole, inset);
  if (box.right <= box.left || box.bottom <= box.top) return;
  const kind = shape.kind.value;
  if (kind === "circle") return circle(box);
  if (kind === "ellipse") return ellipse(box);
  if (kind === "rectangle") return rectSegments(box);
  const own = radiiOf(shape, whole);
  if (!own || !all(...own)) return;
  const less = own.map((radius) => Math.max(0, radius - inset));
  if (less.every((radius) => radius === 0)) return rectSegments(box);
  const radii = cornerRadii(box, { radii: less.map((radius) => ({ x: radius, y: radius })) });
  return cornerSegments(box, radii, (shape.style?.value ?? "continuous") === "continuous");
}

const moves = (change) => (step, box, inset) => {
  const parts = outlineParts(step.of?.value, box, inset);
  const moved = parts && change(step, box);
  return moved && parts.map((part) => ({ ...part, segments: moved(part.segments) }));
};

function scaling(step, box) {
  const [x, y] = pairOf(step.scale, step.x ?? step.by, step.y ?? step.by).map(shareOf);
  const about = anchorIn(box, step.anchor);
  if (!all(x, y, about) || x === 0 || y === 0) return;
  return (segments) => mapped(segments, (px, py) => [about.x + (px - about.x) * x, about.y + (py - about.y) * y]);
}

function transforming({ matrix }) {
  const [a, b, c, d, x, y] = matrix?.value ?? [];
  if (![a, b, c, d, x, y].every(Number.isFinite) || matrix.value.length !== 6 || a * d === b * c) return;
  return (segments) => mapped(segments, (px, py) => [a * px + c * py + x, b * px + d * py + y]);
}

const together = (fillRule) => (first, second) => {
  if (first.length !== 1 || second.length !== 1) return;
  const segments = sideBySide(first[0].segments, second[0].segments);
  return segments && [{ segments, fillRule }];
};
const COMBINED = {
  union: together("nonzero"),
  symmetricDifference: together("evenodd"),
  intersection: (first, second) => [...first, ...second],
  subtracting: (first, second) => {
    const rest = second.length === 1 ? allBut(second[0].segments, first.map(({ segments }) => segments)) : undefined;
    return rest && [...first, { segments: rest, fillRule: "evenodd" }];
  },
};

const STEPS = {
  inset: ({ of, by }, box, inset) => (all(lengthOf(by)) && canInset(of?.value) ? outlineParts(of.value, box, inset + lengthOf(by)) : undefined),
  offset: moves((step) => {
    const [x, y] = pairOf(step.offset, step.x, step.y).map(lengthOf);
    return all(x, y) ? (segments) => shifted(segments, x, y) : undefined;
  }),
  rotation: moves((step, box) => {
    const [degrees, about] = [numberOf(step.angle?.value?.degrees), anchorIn(box, step.anchor)];
    return all(degrees, about) ? (segments) => turned(segments, degrees, about) : undefined;
  }),
  scale: moves(scaling),
  transform: moves(transforming),
  trim: ({ of, from, to }, box, inset) => {
    const [start, end] = [numberOf(from), numberOf(to)];
    const parts = all(start, end) ? outlineParts(of?.value, box, inset) : undefined;
    return parts?.map((part) => ({ ...part, segments: trimSegments(part.segments, start, end) }));
  },
  size: (step, box, inset) => {
    const [width, height] = pairOf(step.size, step.width, step.height).map(lengthOf);
    if (!all(width, height)) return;
    // The two boxes share the point that the anchor names in each.
    const free = { left: box.left, top: box.top, right: box.right - width, bottom: box.bottom - height };
    const at = anchorIn(free, step.anchor);
    if (!at) return;
    return outlineParts(step.of?.value, { left: at.x, top: at.y, right: at.x + width, bottom: at.y + height }, inset);
  },
  ...Object.fromEntries(
    Object.entries(COMBINED).map(([name, combine]) => [
      name,
      ({ of, other, eoFill }, box) => {
        const both = [of, other].map((shape) => outlineParts(shape?.value, box, 0));
        if (!both.every(Boolean)) return;
        const read = (parts) => (eoFill?.value === true ? parts.map((part) => ({ ...part, fillRule: "evenodd" })) : parts);
        return combine(...both.map(read));
      },
    ]),
  ),
};

/** What SwiftUI lets an app inset: the basic shapes, and those turned or moved. */
const canInset = (shape) =>
  typeOf(shape) !== "outline" || (["inset", "offset", "rotation"].includes(shape.step?.value) && canInset(shape.of?.value));

/** The outlines whose common area a shape covers in `box`, each `{ segments, fillRule }`. */
function outlineParts(shape, box, inset) {
  if (["box", "inscribed"].includes(typeOf(shape))) {
    const segments = basicSegments(shape, box, inset);
    return segments && [{ segments, fillRule: "nonzero" }];
  }
  if (typeOf(shape) !== "outline") return;
  if (shape.step) return Object.hasOwn(STEPS, shape.step.value) ? STEPS[shape.step.value](shape, box, inset) : undefined;
  const given = pathOf(shape.path?.value, { angle: "radians" });
  if (typeof given === "string" || inset !== 0) return;
  return [{ segments: pathShapeSegments(given.path.segments), fillRule: given.fillRule }];
}

/** Whether a shape has a leading side. A path the app gives is already the one it draws. */
const mirrors = (shape) =>
  typeOf(shape) === "outline"
    ? [shape.of, shape.other].some((inner) => inner && mirrors(inner.value))
    : shape?.kind?.value === "unevenRoundedRectangle" && CORNERS.some((corner) => shape[corner + "Radius"]?.value !== shape[MIRRORED[corner] + "Radius"]?.value);

/** The parts of a shape's outline in a box of this size, or undefined. */
export function shapeOutline(shape, size, direction) {
  if (!isSized(size)) return;
  const parts = outlineParts(shape, boxOf(size), 0);
  if (!parts || !isKnown(parts)) return;
  if (!mirrors(shape)) return parts;
  if (!["ltr", "rtl"].includes(direction)) return;
  if (direction === "ltr") return parts;
  return parts.map((part) => ({ ...part, segments: mapped(part.segments, (x, y) => [size.width - x, y]) }));
}

const isSized = (size) => [size?.width, size?.height].every((side) => Number.isFinite(side) && side > 0);

/** Why a composed shape among the arguments of a call has no outline yet. */
export function outlineGap(value, size) {
  const isComposed = Object.values(value ?? {}).some((arg) => typeOf(arg?.value) === "outline");
  return isComposed && !isSized(size) ? "The outline of a composed shape needs the laid-out size of the box" : undefined;
}

const ruleOf = (fillRule) => (fillRule === "evenodd" ? { fillRule } : {});

/** The clips of a shape, in shares of the box it was laid out in. */
export function outlineClip(shape, unit, { size, direction }) {
  const parts = unit === undefined && typeOf(shape) === "outline" ? shapeOutline(shape, size, direction) : undefined;
  return parts && { kind: "clipShape", clips: parts.map(({ segments, fillRule }) => ({ shape: { boxPath: { segments: shares(segments, size), ...ruleOf(fillRule) } } })) };
}

/** The outline a shape gives the border, background and shadow of its box: one path. */
export function outlineBox(shape, unit, options) {
  const made = outlineClip(shape, unit, options);
  return made?.clips.length === 1 ? made : undefined;
}

/** `path(in:)` of a shape that is drawn itself: `{ shape, rect }` as a vector path. */
export function shapePath(value, unit, { direction }) {
  const [shape, rect] = [value?.shape?.value, value?.rect?.value];
  const [x, y, width, height] = ["x", "y", "width", "height"].map((name) => (typeof rect?.[name] === "object" ? lengthOf(rect[name]) : rect?.[name]));
  const parts = unit === undefined ? shapeOutline(shape, { width, height }, direction) : undefined;
  // One path has one fill rule, which `Shape.fill(_:style:)` states by itself.
  if (parts?.length !== 1 || parts[0].fillRule !== "nonzero" || ![x, y].every(Number.isFinite)) return;
  return { kind: "clipShape", clips: [{ shape: { path: { segments: shifted(parts[0].segments, x, y) } } }] };
}
