// Graphics layers (Compose `GraphicsLayer`, recorded with `record` and drawn with
// `drawLayer`): commands recorded once and replayed with the layer's own placement and
// effects. The recorder writes the replay as one `drawLayer` fact holding the layer:
//   { layer: { topLeft: { x, y }, size: { width, height }, alpha, blendMode,
//              pivot: { x, y }, scale: { x, y }, rotation (degrees), translation: { x, y },
//              clip, rotationX, rotationY, cameraDistance, colorFilter, renderEffect,
//              shadowElevation, outline: { kind: "rectangle" | "rounded" | "generic", rect,
//              radii, path }, facts: [ recorded facts ] } }
// As Compose documents the properties, the layer is placed at `topLeft`, moved by
// `translation`, and rotated and scaled about `pivot` (the layer's center when it was
// not set), with its content clipped to its outline, or to its size without one, when `clip` is set and composited with
// its alpha and blend mode. Its render effect and color filter become the layer's filters
// (layer-filters.mjs), in the layer's own space. Rotation about x or y and elevation
// shadows are reported.

import {
  cornerRadii,
  pathOf,
  rectSegments,
  roundRectSegments,
} from "../../adapters/native-map/drawn-shapes.mjs";
import { layerFilters } from "./layer-filters.mjs";

const DEGREES = Math.PI / 180;

/** The 2D affine matrix that places a layer's content in its parent. */
export function layerMatrix(layer) {
  const [x0, y0] = [layer.topLeft?.x ?? 0, layer.topLeft?.y ?? 0];
  const [tx, ty] = [layer.translation?.x ?? 0, layer.translation?.y ?? 0];
  const size = layer.size ?? {};
  const [px, py] = [
    layer.pivot?.x ?? (size.width ?? 0) / 2,
    layer.pivot?.y ?? (size.height ?? 0) / 2,
  ];
  const [sx, sy] = [layer.scale?.x ?? 1, layer.scale?.y ?? 1];
  const angle = (layer.rotation ?? 0) * DEGREES;
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  // translate(topLeft + translation + pivot) · rotate · scale · translate(−pivot)
  const [a, b, c, d] = [cos * sx, sin * sx, -sin * sy, cos * sy];
  return [
    a,
    b,
    c,
    d,
    x0 + tx + px - (a * px + c * py),
    y0 + ty + py - (b * px + d * py),
  ];
}

/** Why a layer is not modeled, or undefined. */
function refusal(layer) {
  if ((layer.rotationX ?? 0) !== 0 || (layer.rotationY ?? 0) !== 0)
    return "a graphics layer rotated about x or y needs a perspective transform";
  if ((layer.shadowElevation ?? 0) > 0)
    return "a graphics layer's elevation shadow is not modeled";
  return undefined;
}

const EDGES = {
  rectangle: ({ rect }) => rectSegments(rect),
  rounded: ({ rect, ...corners }) =>
    roundRectSegments(rect, cornerRadii(rect, corners)),
  generic: ({ path }) => pathOf(path, {}).path?.segments,
};

/** What a clipping layer keeps: its own outline, or its size when it has none. */
function clipOf({ clip, outline, size }) {
  if (!clip || !(outline || size)) return [];
  const own = { left: 0, top: 0, right: size?.width, bottom: size?.height };
  const { kind, ...shape } = outline ?? { kind: "rectangle", rect: own };
  const segments = EDGES[kind]?.(shape);
  if (!segments) return "the outline of a graphics layer is not modeled";
  return [{ op: "clip", path: { segments }, fillRule: "nonzero" }];
}

/**
 * The commands that replay a graphics layer. `convert(facts)` converts the recorded facts
 * as the drawing converter converts its own.
 */
export function graphicsLayerCommands(v, { convert, unsupported }) {
  const layer = v.layer;
  if (!layer || !Array.isArray(layer.facts))
    return [
      unsupported(
        "drawLayer",
        "the layer's recorded commands were not recorded",
      ),
    ];
  const reason = refusal(layer);
  if (reason) return [unsupported("drawLayer", reason)];
  const filters = layerFilters({
    effect: layer.renderEffect,
    area: layer.size,
    color: layer.colorFilter,
  });
  if (typeof filters === "string")
    return [unsupported("drawLayer", `a graphics layer's ${filters}`)];
  const clip = clipOf(layer);
  if (typeof clip === "string") return [unsupported("drawLayer", clip)];
  return [
    { op: "save" },
    { op: "transform", matrix: layerMatrix(layer) },
    ...clip,
    {
      op: "beginLayer",
      opacity: layer.alpha ?? 1,
      blend: layer.blendMode ?? "source-over",
      ...(filters.length ? { localFilters: filters } : {}),
    },
    ...convert(layer.facts),
    { op: "endLayer" },
    { op: "restore" },
  ];
}
