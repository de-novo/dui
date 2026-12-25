// Paths computed from other paths, as a recorder writes them in a path value:
//   { combine: { operation, first, second } }   Compose `Path.op`, `and`, `or`, `xor`,
//       `minus`; Android `Path.op`; SwiftUI `union`, `intersection`, `subtracting`,
//       `symmetricDifference`. operation: union | intersect | difference |
//       reverseDifference | xor
//   { reverse: path }                            Compose `Path.reverse`, UIKit `reversing()`,
//                                                AppKit `bezierPathByReversingPath`
//   { trim: { path, from, to } }                 SwiftUI `trimmedPath(from:to:)`, Compose
//                                                and Android `PathMeasure.getSegment` as
//                                                fractions of the length
//   { flatten: { path, flatness } }              AppKit `bezierPathByFlatteningPath`
//   { strokeOutline: { path, stroke } }          SwiftUI `strokedPath`, Core Graphics
//                                                `copy(strokingWithWidth:)`; stroke is a
//                                                paint's strokeWidth, cap, join, miter, dash
//   { normalize: { path, evenOdd } }             SwiftUI `normalized(eoFill:)`
//   { lineClip: { path, by, inside, evenOdd } }  SwiftUI `lineIntersection`,
//                                                `lineSubtraction`
// Reversing, trimming and flattening change the outline and are computed
// (the Rust geometry module). The others are painted from their operands, which is exact: a
// filled boolean combination is its operands filled in a layer with the Porter-Duff
// operators that keep or remove the overlap, a filled stroke outline is the stroke, and
// the lines of a path inside another path's area are its stroke clipped to that area. What
// that cannot express (a stroke of a combination, a combination of combinations under an
// operator) is reported by name.
import {
  flattenSegments,
  reverseSegments,
  trimSegments,
} from "../../adapters/native-map/drawing.mts";

const OPERATIONS = new Set([
  "union",
  "intersect",
  "difference",
  "reverseDifference",
  "xor",
]);
const OPAQUE_PAINT = { alpha: 1, blend: "source-over" };

/**
 * The shape of a path value: `{ kind: "path", path, fillRule, strokable }`, a
 * combination, a stroke outline or the lines of a path clipped by another, or the reason
 * it is not modeled. `pathOf` reads a recorded path into segments.
 */
export function shapeOf(value, pathOf) {
  if (value?.combine) {
    const { operation, first, second } = value.combine;
    if (!OPERATIONS.has(operation))
      return `the path operation ${operation} is not modeled`;
    const [a, b] = [shapeOf(first, pathOf), shapeOf(second, pathOf)];
    if (typeof a === "string") return a;
    if (typeof b === "string") return b;
    return { kind: "combine", operation, first: a, second: b };
  }
  const computed = geometry(value, pathOf);
  if (computed) return computed;
  if (value?.strokeOutline) {
    const inner = shapeOf(value.strokeOutline.path, pathOf);
    if (typeof inner === "string") return inner;
    if (inner.kind !== "path")
      return "the stroke outline of a computed path is not modeled";
    return {
      kind: "outline",
      shape: inner,
      stroke: value.strokeOutline.stroke ?? {},
    };
  }
  if (value?.normalize) {
    const inner = shapeOf(value.normalize.path, pathOf);
    if (typeof inner === "string" || inner.kind !== "path")
      return typeof inner === "string"
        ? inner
        : "a normalized computed path is not modeled";
    return {
      ...inner,
      fillRule: value.normalize.evenOdd ? "evenodd" : "nonzero",
      strokable:
        "the stroke of a normalized path follows an outline that is not computed",
    };
  }
  if (value?.lineClip) {
    const { path, by, inside, evenOdd } = value.lineClip;
    const [lines, area] = [shapeOf(path, pathOf), shapeOf(by, pathOf)];
    if (typeof lines === "string") return lines;
    if (typeof area === "string") return area;
    if (lines.kind !== "path" || area.kind !== "path")
      return "the lines of a computed path are not modeled";
    return {
      kind: "lineClip",
      shape: lines,
      by: { ...area, fillRule: evenOdd ? "evenodd" : "nonzero" },
      inside: inside !== false,
    };
  }
  const read = pathOf(value);
  return typeof read === "string"
    ? read
    : { kind: "path", ...read, strokable: true };
}

/** Reversed, trimmed and flattened paths: their segments are computed. */
function geometry(value, pathOf) {
  const [key, inner, compute] = value?.reverse
    ? ["reverse", value.reverse, reverseSegments]
    : value?.trim
      ? [
          "trim",
          value.trim.path,
          (s) => trimSegments(s, value.trim.from ?? 0, value.trim.to ?? 1),
        ]
      : value?.flatten
        ? [
            "flatten",
            value.flatten.path,
            (s) => flattenSegments(s, value.flatten.flatness ?? 0.6),
          ]
        : [];
  if (!key) return undefined;
  const shape = shapeOf(inner, pathOf);
  if (typeof shape === "string") return shape;
  if (shape.kind !== "path")
    return `the ${key} of a computed path is not modeled`;
  return { ...shape, path: { segments: compute(shape.path.segments) } };
}

/**
 * The commands that paint a shape. `painted(path, paint, fillRule, forceStroke)` paints a
 * plain path with a recorded paint, or reports the paint.
 */
export function shapeCommands(shape, paint = {}, { painted, unsupported }) {
  const style = paint?.style ?? "fill";
  const stroked = style === "stroke" || style === "fillAndStroke";
  if (shape.kind === "path") {
    if (stroked && shape.strokable !== true)
      return [unsupported("path", shape.strokable)];
    return painted(shape.path, paint, shape.fillRule);
  }
  if (shape.kind === "outline") {
    if (stroked)
      return [
        unsupported("path", "the stroke of a stroke outline is not modeled"),
      ];
    return painted(shape.shape.path, {
      ...paint,
      ...shape.stroke,
      style: "stroke",
    });
  }
  if (shape.kind === "lineClip") {
    if (style !== "stroke")
      return [
        unsupported(
          "path",
          "filling the lines of a path inside another is not modeled",
        ),
      ];
    if ((paint.cap ?? "butt") !== "butt")
      return [
        unsupported(
          "path",
          "cut lines with caps other than butt are not modeled",
        ),
      ];
    return lineClipCommands(shape, paint, painted);
  }
  if (stroked)
    return [
      unsupported(
        "path",
        "the stroke of a boolean path combination is not modeled",
      ),
    ];
  const parts = combined(shape, { ...paint, ...OPAQUE_PAINT }, painted);
  if (!parts)
    return [
      unsupported(
        "path",
        "a path combination as the second operand of an operator other than union is not modeled",
      ),
    ];
  return layer(paint.alpha ?? 1, paint.blend ?? "source-over", parts);
}

function layer(opacity, blend, commands) {
  return [
    { op: "save" },
    { op: "beginLayer", opacity, blend },
    ...commands,
    { op: "endLayer" },
    { op: "restore" },
  ];
}

/** The commands that fill the area of a shape with `blend`, or undefined. */
function region(shape, paint, blend, painted) {
  if (shape.kind === "path")
    return painted(shape.path, { ...paint, blend }, shape.fillRule);
  if (shape.kind === "outline")
    return painted(shape.shape.path, {
      ...paint,
      ...shape.stroke,
      style: "stroke",
      blend,
    });
  if (shape.kind !== "combine" || blend !== "source-over") return undefined;
  const parts = combined(shape, paint, painted);
  return parts && layer(1, "source-over", parts);
}

/**
 * The commands of a combination in a layer of its own: the destination operand, then the
 * source operand with the operator that keeps or removes their overlap.
 */
function combined({ operation, first, second }, paint, painted) {
  const pair = (a, b, op) => {
    const [x, y] = [
      region(a, paint, "source-over", painted),
      region(b, paint, op, painted),
    ];
    return x && y ? [...x, ...y] : undefined;
  };
  if (operation === "union") return pair(first, second, "source-over");
  if (operation === "intersect") return pair(first, second, "destination-in");
  if (operation === "difference") return pair(first, second, "destination-out");
  if (operation === "reverseDifference")
    return pair(second, first, "destination-out");
  const [left, right] = [
    pair(first, second, "destination-out"),
    pair(second, first, "destination-out"),
  ];
  return left && right
    ? [...layer(1, "source-over", left), ...layer(1, "source-over", right)]
    : undefined;
}

/** The stroke of a path's lines inside (a clip) or outside (removed in a layer) an area. */
function lineClipCommands(shape, paint, painted) {
  if (shape.inside)
    return [
      { op: "save" },
      { op: "clip", path: shape.by.path, fillRule: shape.by.fillRule },
      ...painted(shape.shape.path, paint, shape.shape.fillRule, true),
      { op: "restore" },
    ];
  const stroke = painted(
    shape.shape.path,
    { ...paint, ...OPAQUE_PAINT },
    "nonzero",
    true,
  );
  const away = painted(
    shape.by.path,
    { ...paint, style: "fill", alpha: 1, blend: "destination-out" },
    shape.by.fillRule,
  );
  return layer(paint.alpha ?? 1, paint.blend ?? "source-over", [
    ...stroke,
    ...away,
  ]);
}

/** The clip commands of a shape: an intersection is two clips. */
export function clipCommands(shape, unsupported) {
  if (shape.kind === "path")
    return [{ op: "clip", path: shape.path, fillRule: shape.fillRule }];
  if (shape.kind === "combine" && shape.operation === "intersect") {
    const [a, b] = [
      clipCommands(shape.first, unsupported),
      clipCommands(shape.second, unsupported),
    ];
    return [...a, ...b];
  }
  return [
    unsupported(
      "clipPath",
      `a clip to a ${shape.kind === "combine" ? `${shape.operation} of paths` : "computed path"} is not modeled`,
    ),
  ];
}
