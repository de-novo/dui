// The outline of a vector shape and the user-space rectangle a drawing shows, for inputs set
// on their own: `CAShapeLayer.path`, the `pathData` of an Android or Compose vector and its
// viewport. A whole vector image arrives as one drawing instead (scripts/platforms/vector-image.mjs).
import { pathOf } from "./drawn-shapes.mjs";
import { segmentsOf, subpaths } from "./path-geometry.mjs";

const NAMES = { quad: "quadratic" };

/** Drawing segments as the segments of a model `path` shape: arcs become cubic curves. */
export const pathShapeSegments = (segments) =>
  segmentsOf(subpaths(segments)).map((s) => ({ ...s, kind: NAMES[s.kind] ?? s.kind }));

/** A recorded path (`{ fillType, segments }` or `{ fillType, data }`), a path data string or a
 * list of path nodes. `space: "layer"` marks a layer's space, whose y axis must run down. */
export function pathOutline(value, unit, { space, yAxis }) {
  if (unit !== undefined) return;
  if (value === null) return { kind: "keyword", value: "none" };
  if (space === "layer" && yAxis !== "down") return;
  if (typeof value === "string") value = { data: value };
  if (Array.isArray(value)) value = { segments: value };
  if (typeof value !== "object" || (!Array.isArray(value.segments) && typeof value.data !== "string"))
    return;
  // The shadow of a layer is filled where its path winds: a `CGPath` has no fill rule.
  if (space === "layer") value = { ...value, fillType: "nonzero" };
  const outline = pathOf(value, { angle: "radians" });
  if (typeof outline === "string" || outline.path.segments.length === 0) return;
  const segments = pathShapeSegments(outline.path.segments);
  return { kind: "clipShape", clips: [{ shape: { path: { segments } } }] };
}

/** `viewportWidth` and `viewportHeight`: the size of the drawing's space, from its origin. */
export function vectorViewport(entries) {
  const sides = {};
  for (const { fact, rule } of entries) {
    if (fact.unit !== undefined || !Number.isFinite(fact.value) || fact.value <= 0) return;
    sides[rule.part] = { value: fact.value, unit: "px" };
  }
  const { width, height } = sides;
  if (!width || !height) return;
  const zero = { value: 0, unit: "px" };
  const clips = [{ shape: { xywh: { x: zero, y: zero, width, height } } }];
  return [{ property: "vectorViewBox", value: { kind: "clipShape", clips } }];
}
