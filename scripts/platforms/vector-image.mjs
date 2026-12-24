// Vector images: a tree of groups and paths in a viewport, drawn into a rectangle. The
// Compose `ImageVector` (`VectorPainter`, `GroupComponent`, `PathComponent`) and Android
// `VectorDrawable` share it: each group moves its children by
//   translate(translation + pivot) · rotate(rotation) · scale(scale) · translate(-pivot)
// and may clip them to its path; each path is filled, then stroked, with its own alpha.
// The recorder writes the tree it draws as one fact (docs/en/source-model.md, Drawings):
//   { rect, viewport: { width, height }, alpha, mirrored, tint: { color, blend },
//     root: group }
//   group { rotation (degrees), pivot: { x, y }, scale: { x, y }, translation: { x, y },
//           clip: path, children: [ { group } | { path } ] }
//   path  { path, fill: paint, fillAlpha, stroke: paint, strokeAlpha, strokeWidth, cap,
//           join, miter, trimStart, trimEnd, trimOffset }

import { contourCount, trimSegments } from "../../adapters/native-map/path-geometry.mjs";

const MAX_DEPTH = 64;

/**
 * The commands that draw a vector image. `painted(path, paint, fillRule)` and
 * `pathOf(value)` are the drawing converter's own, so a vector image paints and reads
 * paths as every other command does.
 */
export function vectorImageCommands(v, { painted, pathOf, unsupported }) {
  const { rect, viewport } = v;
  if (!rect || !(viewport?.width > 0) || !(viewport?.height > 0))
    return [
      unsupported("vectorImage", "the viewport or rectangle was not recorded"),
    ];
  const width = rect.right - rect.left;
  const height = rect.bottom - rect.top;
  const mirror = v.mirrored
    ? [{ op: "transform", matrix: [-1, 0, 0, 1, width, 0] }]
    : [];
  const tinted = v.tint?.color !== undefined;
  // A tint is a color filter on the image; `source-in` keeps the image's shape. Other
  // filter modes blend the tint with each pixel, which a fill does not express.
  if (tinted && (v.tint.blend ?? "source-in") !== "source-in")
    return [
      unsupported(
        "vectorImage",
        `the tint mode ${v.tint.blend} is not modeled`,
      ),
    ];
  const alpha = v.alpha ?? 1;
  const layer = tinted || alpha !== 1;
  const body = group(v.root ?? {}, { painted, pathOf, unsupported }, 0);
  const tint = tinted
    ? painted(
        {
          segments: [
            { kind: "move", x: 0, y: 0 },
            { kind: "line", x: viewport.width, y: 0 },
            { kind: "line", x: viewport.width, y: viewport.height },
            { kind: "line", x: 0, y: viewport.height },
            { kind: "close" },
          ],
        },
        { color: v.tint.color, blend: "source-in" },
      )
    : [];
  return [
    { op: "save" },
    { op: "transform", matrix: [1, 0, 0, 1, rect.left, rect.top] },
    ...mirror,
    {
      op: "transform",
      matrix: [width / viewport.width, 0, 0, height / viewport.height, 0, 0],
    },
    ...(layer
      ? [{ op: "beginLayer", opacity: alpha, blend: "source-over" }]
      : []),
    ...body,
    ...tint,
    ...(layer ? [{ op: "endLayer" }] : []),
    { op: "restore" },
  ];
}

/** The matrix of a group, in the order the platforms apply it. */
export function groupMatrix(g) {
  const px = g.pivot?.x ?? 0;
  const py = g.pivot?.y ?? 0;
  const sx = g.scale?.x ?? 1;
  const sy = g.scale?.y ?? 1;
  const a = ((g.rotation ?? 0) * Math.PI) / 180;
  const [cos, sin] = [Math.cos(a), Math.sin(a)];
  const tx = (g.translation?.x ?? 0) + px;
  const ty = (g.translation?.y ?? 0) + py;
  // T(t + p) · R · S · T(-p)
  const m = [cos * sx, sin * sx, -sin * sy, cos * sy, 0, 0];
  m[4] = tx - (m[0] * px + m[2] * py);
  m[5] = ty - (m[1] * px + m[3] * py);
  return m;
}

const IDENTITY = [1, 0, 0, 1, 0, 0];

function group(g, helpers, depth) {
  if (depth > MAX_DEPTH)
    return [helpers.unsupported("vectorImage", "the group tree is too deep")];
  const matrix = groupMatrix(g);
  const moved = matrix.some((value, k) => value !== IDENTITY[k]);
  const clip = g.clip ? helpers.pathOf(g.clip) : undefined;
  if (typeof clip === "string")
    return [helpers.unsupported("vectorImage", clip)];
  const children = (g.children ?? []).flatMap((child) =>
    child.group
      ? group(child.group, helpers, depth + 1)
      : child.path
        ? pathEntry(child.path, helpers)
        : [],
  );
  if (!moved && !clip) return children;
  return [
    { op: "save" },
    ...(moved ? [{ op: "transform", matrix }] : []),
    ...(clip ? [{ op: "clip", ...clip }] : []),
    ...children,
    { op: "restore" },
  ];
}

/**
 * The stroked segments of a trimmed path, `undefined` when it is not trimmed, or why it
 * is not modeled. Android documents `trimPathStart` and `trimPathEnd` as the fractions
 * of the path kept and `trimPathOffset` as a shift of that region that may include the
 * start and the end, so a shifted region past the end continues at the start. A trim is
 * kept on one contour, the case every reading of the trim agrees on, and on the stroke.
 */
function trimmedStroke(p, segments) {
  const [start, end, offset] = [
    p.trimStart ?? 0,
    p.trimEnd ?? 1,
    p.trimOffset ?? 0,
  ];
  if (start === 0 && end === 1 && offset === 0) return undefined;
  if (p.fill) return "a filled trimmed vector path is not modeled";
  if (contourCount(segments) > 1)
    return "a trimmed vector path of more than one contour is not modeled";
  if (!(start >= 0 && end <= 1 && start <= end))
    return "a vector path trim outside 0 to 1 is not modeled";
  const shift = offset - Math.floor(offset);
  const [from, to] = [start + shift, end + shift];
  if (to <= 1) return trimSegments(segments, from, to);
  if (from >= 1) return trimSegments(segments, from - 1, to - 1);
  return [
    ...trimSegments(segments, from, 1),
    ...trimSegments(segments, 0, to - 1),
  ];
}

function pathEntry(p, { painted, pathOf, unsupported }) {
  const shape = pathOf(p.path);
  if (typeof shape === "string") return [unsupported("vectorImage", shape)];
  const stroked = trimmedStroke(p, shape.path.segments);
  if (typeof stroked === "string") return [unsupported("vectorImage", stroked)];
  // Both platforms default a path's stroke width to 0, a hairline of one device pixel.
  if (p.stroke && !(p.strokeWidth > 0))
    return [
      unsupported("vectorImage", "a hairline stroke (width 0) is not modeled"),
    ];
  const alpha = (paint, own) => (paint.alpha ?? 1) * (own ?? 1);
  return [
    ...(p.fill
      ? painted(
          shape.path,
          { ...p.fill, alpha: alpha(p.fill, p.fillAlpha), style: "fill" },
          shape.fillRule,
        )
      : []),
    ...(p.stroke
      ? painted(stroked ? { segments: stroked } : shape.path, {
          ...p.stroke,
          alpha: alpha(p.stroke, p.strokeAlpha),
          style: "stroke",
          strokeWidth: p.strokeWidth,
          cap: p.cap ?? "butt",
          join: p.join ?? "miter",
          miter: p.miter ?? 4,
        })
      : []),
  ];
}
