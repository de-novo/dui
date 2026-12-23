// Triangle meshes with a color at each vertex (Compose and Android `Canvas.drawVertices`,
// Flutter `Canvas.drawVertices`). The recorder writes one `vertices` fact:
//   { mode: triangles | triangleStrip | triangleFan, positions: [{ x, y }] or [x, y, ...],
//     colors: [color], indices: [number], textureCoordinates, colorBlend, paint }
// The mode makes triangles of the vertices (or of `indices` into them, when given): each
// three in turn, each three consecutive ones, or the first with each consecutive pair.
// The color inside a triangle is the vertex colors weighted by the point's barycentric
// coordinates. Compose and Flutter document how the colors meet the paint: the paint is
// the source, the vertex colors the destination, combined by `colorBlend`; `dst` keeps
// only the vertex colors and `src` only the paint.
//
// A barycentric coordinate is an affine function that is 1 at its vertex and 0 on the
// opposite side, which is exactly a linear gradient from that side to the vertex. So a
// triangle is three fills of itself, each with the gradient from its vertex color at
// alpha 0 to the color, added with `lighter` inside a layer: the premultiplied sum is
// the weighted color. Neighbouring triangles add their antialiased coverage along a shared
// edge to one. Vertex colors with alpha, texture coordinates (they map an image shader),
// and triangles that overlap one another (they would add where the platform paints one
// over the other) are reported.

const MAX_TRIANGLES = 4096;

function pointsOf(list) {
  if (!Array.isArray(list)) return [];
  if (list.every((p) => typeof p === "number")) {
    const out = [];
    for (let k = 0; k + 1 < list.length; k += 2)
      out.push({ x: list[k], y: list[k + 1] });
    return out;
  }
  return list.map((p) => ({ x: p?.x, y: p?.y }));
}

/** The vertex index triples of a mode, or the reason there are none. */
export function triangles(mode, count) {
  const out = [];
  if (mode === "triangles")
    for (let k = 0; k + 2 < count; k += 3) out.push([k, k + 1, k + 2]);
  else if (mode === "triangleStrip")
    for (let k = 0; k + 2 < count; k++) out.push([k, k + 1, k + 2]);
  else if (mode === "triangleFan")
    for (let k = 1; k + 1 < count; k++) out.push([0, k, k + 1]);
  else return `the vertex mode ${mode} is not modeled`;
  return out;
}

const cross = (o, a, b) =>
  (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);

/** Whether the insides of two triangles overlap: no side of either separates them. */
function overlap(a, b) {
  const EPS = 1e-9;
  for (const [p, q] of [
    [a, b],
    [b, a],
  ]) {
    const turn = Math.sign(cross(p[0], p[1], p[2]));
    for (let k = 0; k < 3; k++) {
      const [s, t] = [p[k], p[(k + 1) % 3]];
      if (q.every((v) => turn * cross(s, t, v) <= EPS)) return false;
    }
  }
  return true;
}

const opaque = (c) =>
  Array.isArray(c)
    ? c[3] === 255
    : typeof c === "string" && (c.length === 7 || /ff$/i.test(c));
const clear = (c) =>
  Array.isArray(c) ? [c[0], c[1], c[2], 0] : c.slice(0, 7) + "00";

/** The point of the line through `a` and `b` nearest to `p`. */
function foot(p, a, b) {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy);
  return { x: a.x + t * dx, y: a.y + t * dy };
}

const outline = ([a, b, c]) => [
  { kind: "move", ...a },
  { kind: "line", ...b },
  { kind: "line", ...c },
  { kind: "close" },
];

/** The weighted colors of one triangle as three gradient fills added together. */
function triangleFills(points, colors, painted) {
  const path = { segments: outline(points) };
  return [0, 1, 2].flatMap((k) => {
    const [v, a, b] = [points[k], points[(k + 1) % 3], points[(k + 2) % 3]];
    const shader = {
      kind: "linear",
      from: foot(v, a, b),
      to: v,
      colors: [clear(colors[k]), colors[k]],
      stops: [0, 1],
    };
    return painted(path, { shader, blend: "lighter", style: "fill" });
  });
}

/** The mesh's triangles as point and color triples, or the reason they are not drawn. */
function meshOf(v) {
  const positions = pointsOf(v.positions);
  const colors = v.colors ?? [];
  if (positions.some((p) => !Number.isFinite(p.x) || !Number.isFinite(p.y)))
    return "a vertex position was not recorded";
  if (v.textureCoordinates?.length)
    return "texture coordinates map the paint's image shader, which is not modeled";
  const order = v.indices?.length ? v.indices : positions.map((_, k) => k);
  if (order.some((k) => !(k >= 0 && k < positions.length)))
    return "an index points past the vertices";
  const triples = triangles(v.mode ?? "triangles", order.length);
  if (typeof triples === "string") return triples;
  if (triples.length > MAX_TRIANGLES)
    return `more than ${MAX_TRIANGLES} triangles are not drawn`;
  const mesh = triples
    .map((t) => t.map((k) => order[k]))
    .map((t) => ({
      points: t.map((k) => positions[k]),
      colors: t.map((k) => colors[k]),
    }))
    .filter(({ points }) => Math.abs(cross(...points)) > 1e-9);
  for (let i = 0; i < mesh.length; i++)
    for (let j = i + 1; j < mesh.length; j++)
      if (overlap(mesh[i].points, mesh[j].points))
        return "triangles that overlap are painted one over another, which a sum does not draw";
  return mesh;
}

/**
 * The commands that draw a mesh. `painted(path, paint, fillRule)` and the set of model
 * `blends` are the drawing converter's own.
 */
export function vertexCommands(v, { painted, unsupported, blends }) {
  const mesh = meshOf(v);
  if (typeof mesh === "string") return [unsupported("drawVertices", mesh)];
  if (!mesh.length) return [];
  const paint = v.paint ?? {};
  const union = { segments: mesh.flatMap(({ points }) => outline(points)) };
  const colorBlend = v.colorBlend ?? "dst";
  if (colorBlend === "src") return painted(union, { ...paint, style: "fill" });
  if (mesh.some(({ colors }) => colors.length !== 3 || !colors.every(opaque)))
    return [
      unsupported(
        "drawVertices",
        "vertex colors with alpha are interpolated in a form the platforms do not document",
      ),
    ];
  const blend = paint.blend ?? "source-over";
  if (!blends.has(blend))
    return [unsupported("blend", `the blend ${blend} is not modeled`)];
  const body = mesh.flatMap(({ points, colors }) =>
    triangleFills(points, colors, painted),
  );
  // The paint over the colors with `colorBlend`, inside the triangles only.
  const over =
    colorBlend === "dst"
      ? []
      : painted(union, { ...paint, blend: colorBlend, style: "fill" });
  return [
    { op: "beginLayer", opacity: 1, blend },
    ...body,
    ...over,
    { op: "endLayer" },
  ];
}
