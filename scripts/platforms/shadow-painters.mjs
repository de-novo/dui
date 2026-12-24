// Compose's shadow painters (`ShadowContext.createDropShadowPainter`,
// `createInnerShadowPainter`, `Modifier.dropShadow`, `Modifier.innerShadow`). The recorder
// writes one fact for a painter that draws:
//   { outline: { kind: rectangle | rounded | generic, rect, radii | path }, shadow:
//     { radius, spread, offset: { x, y }, color | shader, alpha, blend } }
// Compose documents the parts of a shadow, not how the outline grows or how wide the blur
// is. Measured with Compose Multiplatform 1.13 (rules/controls/measured/compose-drawing.v1.json):
//   - the blur's standard deviation is blurSigma(radius), as for a BlurEffect;
//   - a spread moves every edge of the outline outward (inward for an inner shadow) by its
//     length. Round corners keep their radius, and the corners of a path are cut at the
//     path's own rectangle, moved by the spread as well;
//   - a drop shadow lies under the whole shape and ends one radius outside its outline's
//     rectangle, where the blur has not faded out yet;
//   - an inner shadow is what the blurred inner outline leaves of the shape.
import {
  rectSegments,
  roundRectSegments,
  cornerRadii,
} from "../../adapters/native-map/drawn-shapes.mjs";
import { blurSigma } from "./layer-filters.mjs";

const PLAIN = { opacity: 1, blend: "source-over" };
const BLACK = { source: { kind: "color", color: "#000000ff" }, ...PLAIN };

const moved = (rect, by, { x = 0, y = 0 } = {}) => ({
  left: rect.left - by + x,
  top: rect.top - by + y,
  right: rect.right + by + x,
  bottom: rect.bottom + by + y,
});

const filled = (segments, paint = BLACK, fillRule = "nonzero") => ({
  op: "fill",
  path: { segments },
  paint,
  fillRule,
});
const clipped = (segments, fillRule = "nonzero") => ({
  op: "clip",
  path: { segments },
  fillRule,
});

/** The outline as a rectangle with corners or a path, or the reason there is none. */
function outlineOf(outline, pathOf) {
  const { rect } = outline ?? {};
  if (!rect) return "the outline of the shadow was not recorded";
  if (outline.kind === "rectangle")
    return { rect, grown: (by) => rectSegments(moved(rect, by)) };
  if (outline.kind === "rounded") {
    const [first, ...rest] = outline.radii ?? [];
    if (!first || rest.some((r) => r.x !== first.x || r.y !== first.y))
      return "a shadow of corners of different sizes is not modeled";
    return {
      rect,
      grown: (by) => {
        const to = moved(rect, by);
        return roundRectSegments(to, cornerRadii(to, { radii: [first] }));
      },
    };
  }
  const read = pathOf(outline.path);
  if (typeof read === "string") return read;
  return { rect, path: read.path.segments, fillRule: read.fillRule };
}

/** The commands that draw the outline moved out or in by the spread, in opaque black. */
function spread(outline, by) {
  if (!outline.path) return [filled(outline.grown(by))];
  const shape = filled(outline.path, BLACK, outline.fillRule);
  if (by === 0) return [shape];
  const band = {
    op: "stroke",
    path: { segments: outline.path },
    paint: { ...BLACK, blend: by > 0 ? "source-over" : "destination-out" },
    stroke: {
      width: 2 * Math.abs(by),
      cap: "butt",
      join: "miter",
      miterLimit: 4,
    },
  };
  return [clipped(rectSegments(moved(outline.rect, by))), shape, band];
}

/** The shadow's color or brush in place of the black of what is drawn before it. */
const inked = (paint) => ({
  op: "fill",
  paint: { ...paint, ...PLAIN, blend: "source-in" },
  fillRule: "nonzero",
  wholeDrawing: true,
});

/** The commands of a shadow painter; `inner` for the shadow inside the shape. */
export function shadowCommands(v, inner, { paintOf, pathOf, unsupported }) {
  const { shadow = {} } = v;
  const refuse = (reason) => [unsupported("shadow", reason)];
  const outline = outlineOf(v.outline, pathOf);
  if (typeof outline === "string") return refuse(outline);
  const paint = paintOf({
    color: shadow.color,
    shader: shadow.shader,
    alpha: shadow.alpha,
    blend: shadow.blend,
  });
  if (typeof paint === "string") return refuse(paint);
  const deviation = blurSigma(shadow.radius ?? 0);
  const { x = 0, y = 0 } = shadow.offset ?? {};
  const by = shadow.spread ?? 0;
  const whole = inner
    ? outline.path
      ? clipped(outline.path, outline.fillRule)
      : clipped(outline.grown(0))
    : clipped(
        rectSegments(moved(outline.rect, by + (shadow.radius ?? 0), { x, y })),
      );
  const filter = inner
    ? {
        kind: "shadow",
        color: "#000000ff",
        stdDeviation: deviation,
        dx: 0,
        dy: 0,
        only: true,
        inverted: true,
      }
    : { kind: "blur", stdDeviationX: deviation, stdDeviationY: deviation };
  return [
    { op: "save" },
    whole,
    { op: "beginLayer", opacity: paint.opacity, blend: paint.blend },
    {
      op: "beginLayer",
      ...PLAIN,
      ...(inner || deviation ? { localFilters: [filter] } : {}),
    },
    { op: "save" },
    { op: "transform", matrix: [1, 0, 0, 1, x, y] },
    ...spread(outline, inner ? -by : by),
    { op: "restore" },
    { op: "endLayer" },
    inked(paint),
    { op: "endLayer" },
    { op: "restore" },
  ];
}
