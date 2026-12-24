// The outlines of drawing calls as the model's path segments: rectangles, ovals, arcs and
// recorded paths ({ fillType, segments } or { fillType, data }, segments as path-data.mjs
// reads them). `rule` is the API's entry in rules/input/drawing.v1.json, which names the
// unit of its angles.
import { newPen, nodeSegments, pathDataSegments } from "./path-data.mjs";
import { superellipseSegments } from "./rounded-superellipse.mjs";

export const TURN = 2 * Math.PI;

/** An angle of the API in radians. */
export const rad = (angle, rule) =>
  rule.angles === "degrees" ? (angle * Math.PI) / 180 : angle;

const box = ({ left, top, width, height, right = left + width, bottom = top + height }) => [left, top, right, bottom];

export function ellipseArc(rect, start, sweep) {
  const [l, t, r, b] = box(rect);
  return {
    kind: "arc",
    cx: (l + r) / 2,
    cy: (t + b) / 2,
    rx: (r - l) / 2,
    ry: (b - t) / 2,
    rotation: 0,
    start,
    end: start + sweep,
    counterclockwise: sweep < 0,
  };
}

export function rectSegments(rect) {
  const [l, t, r, b] = box(rect);
  return [
    { kind: "move", x: l, y: t },
    { kind: "line", x: r, y: t },
    { kind: "line", x: r, y: b },
    { kind: "line", x: l, y: b },
    { kind: "close" },
  ];
}

/**
 * The radii of a rectangle's corners (top left, top right, bottom right, bottom left) from
 * a call's `radii`, or `rx` and `ry` of all four. Radii that together are longer than a side
 * shrink in one proportion, as Skia, Flutter and CSS do.
 */
export function cornerRadii({ left, top, right, bottom }, { radii, rx, ry }) {
  const listed = radii?.length ? radii : [{ x: rx, y: ry ?? rx }];
  const corners = Array.from({ length: 4 }, (_, at) => {
    const { x, y } = listed[listed.length === 4 ? at : 0];
    return x > 0 && y > 0 ? { x, y } : { x: 0, y: 0 };
  });
  const [tl, tr, br, bl] = corners;
  const fits = (length, first, second) =>
    first + second > length ? length / (first + second) : 1;
  const scale = Math.min(
    fits(right - left, tl.x, tr.x),
    fits(right - left, bl.x, br.x),
    fits(bottom - top, tl.y, bl.y),
    fits(bottom - top, tr.y, br.y),
  );
  return corners.map(({ x, y }) => ({ x: x * scale, y: y * scale }));
}

/** A rectangle with elliptical corners; `radii` as cornerRadii gives them. */
export function roundRectSegments(rect, radii) {
  const [l, t, r, b] = box(rect);
  const [tl, tr, br, bl] = radii;
  const corner = ({ x, y }, cornerX, cornerY, inX, inY, start) =>
    x > 0 && y > 0
      ? {
          kind: "arc",
          cx: cornerX + inX * x,
          cy: cornerY + inY * y,
          rx: x,
          ry: y,
          rotation: 0,
          start,
          end: start + TURN / 4,
          counterclockwise: false,
        }
      : { kind: "line", x: cornerX, y: cornerY };
  return [
    { kind: "move", x: l + tl.x, y: t },
    corner(tr, r, t, -1, 1, -TURN / 4),
    corner(br, r, b, -1, -1, 0),
    corner(bl, l, b, 1, -1, TURN / 4),
    corner(tl, l, t, 1, 1, TURN / 2),
    { kind: "close" },
  ];
}

/**
 * One recorded path segment as model segments, with the pen kept in `pen`. Path data
 * nodes (`moveTo`, `lineTo`, curves, end-point arcs, `close` and their relative forms)
 * and `svg` path strings follow `path-data.mjs`; the shape and oval-arc segments below are
 * the platforms' own.
 */
function segment(s, pen, rule) {
  const data = nodeSegments(s, pen);
  if (data) return data;
  const out = shapeSegment(s, pen, rule);
  if (out) {
    delete pen.cubic;
    delete pen.quad;
  }
  return out;
}

function shapeSegment(s, pen, rule) {
  const end = (x, y) => {
    pen.x = x;
    pen.y = y;
  };
  if (s.op === "svg") {
    // A path string appended to a path starts its own pen at the origin.
    const own = newPen();
    const out = pathDataSegments(String(s.data ?? ""), own);
    if (typeof out === "string") return undefined;
    Object.assign(pen, own);
    return out;
  }
  if (s.op === "addRect") return rectSegments(s.rect);
  if (s.op === "addOval")
    return [ellipseArc(s.rect, 0, TURN), { kind: "close" }];
  if (s.op === "addRoundRect")
    return roundRectSegments(s.rect, cornerRadii(s.rect, s));
  if (s.op === "addRSuperellipse")
    return superellipseSegments(s.rect, cornerRadii(s.rect, s));
  if (s.op === "addArc" || (s.op === "arcTo" && s.rect)) {
    const arc = ellipseArc(s.rect, rad(s.start, rule), rad(s.sweep, rule));
    const first = s.op === "addArc" || s.forceMoveTo;
    const startX = arc.cx + arc.rx * Math.cos(arc.start);
    const startY = arc.cy + arc.ry * Math.sin(arc.start);
    end(
      arc.cx + arc.rx * Math.cos(arc.end),
      arc.cy + arc.ry * Math.sin(arc.end),
    );
    return first ? [{ kind: "move", x: startX, y: startY }, arc] : [arc];
  }
  return undefined;
}

export function pathOf(value, rule) {
  const pen = newPen();
  const segments = [];
  const recorded =
    typeof value?.data === "string"
      ? [{ op: "svg", data: value.data }]
      : (value?.segments ?? []);
  for (const s of recorded) {
    const out = segment(s, pen, rule);
    if (!out) return `the path segment ${s.op} is not modeled`;
    segments.push(...out);
  }
  return {
    path: { segments },
    fillRule: value?.fillType === "evenodd" ? "evenodd" : "nonzero",
  };
}
