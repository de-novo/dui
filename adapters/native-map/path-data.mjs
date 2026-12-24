// Path data: the SVG path vocabulary that vector images write their outlines in
// (SVG 2 §9.3, https://www.w3.org/TR/SVG2/paths.html#PathData). Compose `PathNode`,
// `PathBuilder` and `PathParser`, Android vector drawable `pathData` and `Path.addSvg`
// use the same commands: move, line, horizontal and vertical line, cubic and quadratic
// curves with their reflected forms, elliptical arcs to an end point, and close, each
// absolute or relative. This module turns path strings and node lists into the model's
// path segments (docs/en/source-model.md, Drawings).

const TURN = 2 * Math.PI;

/** A new pen: the current point, the subpath start and the last control points. */
export const newPen = () => ({ x: 0, y: 0, start: { x: 0, y: 0 } });

const LETTERS = {
  M: "moveTo",
  L: "lineTo",
  H: "horizontalTo",
  V: "verticalTo",
  C: "curveTo",
  S: "reflectiveCurveTo",
  Q: "quadTo",
  T: "reflectiveQuadTo",
  A: "arcTo",
  Z: "close",
};
const FIELDS = {
  moveTo: ["x", "y"],
  lineTo: ["x", "y"],
  horizontalTo: ["x"],
  verticalTo: ["y"],
  curveTo: ["x1", "y1", "x2", "y2", "x", "y"],
  reflectiveCurveTo: ["x2", "y2", "x", "y"],
  quadTo: ["x1", "y1", "x", "y"],
  reflectiveQuadTo: ["x", "y"],
  arcTo: ["rx", "ry", "rotation", "largeArc", "sweep", "x", "y"],
  close: [],
};
const NUMBER = /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?/;

/**
 * The nodes of an SVG path string, or the reason it is not valid path data. As SVG 2
 * §9.3.9 asks, a string that breaks off keeps the nodes before the error; the reason is
 * returned only when no node was read.
 */
export function parsePathData(text) {
  const nodes = [];
  let at = 0;
  let command;
  const skip = () => {
    while (at < text.length && /[\s,]/.test(text[at])) at += 1;
  };
  const flag = () => {
    skip();
    const c = text[at];
    if (c !== "0" && c !== "1") return undefined;
    at += 1;
    return c === "1";
  };
  const number = () => {
    skip();
    const match = NUMBER.exec(text.slice(at));
    if (!match) return undefined;
    at += match[0].length;
    return Number(match[0]);
  };
  for (skip(); at < text.length; skip()) {
    const letter = text[at];
    if (/[a-zA-Z]/.test(letter)) {
      const op = LETTERS[letter.toUpperCase()];
      if (!op) break;
      command = { op, relative: letter !== letter.toUpperCase() };
      at += 1;
      if (op === "close") {
        nodes.push({ op: "close" });
        command = undefined;
        continue;
      }
    } else if (!command) break;
    const node = read(command, number, flag);
    if (!node) break;
    nodes.push(node);
    // Coordinates after a move are lines (SVG 2 §9.3.3).
    if (command.op === "moveTo") command = { ...command, op: "lineTo" };
  }
  if (!nodes.length && text.trim())
    return "the path data does not start with a command";
  return nodes;
}

function read(command, number, flag) {
  const node = {
    op: command.relative ? relative(command.op) : command.op,
  };
  for (const field of FIELDS[command.op]) {
    const value = field === "largeArc" || field === "sweep" ? flag() : number();
    if (value === undefined) return undefined;
    node[field] = value;
  }
  return node;
}

const relative = (op) => "relative" + op[0].toUpperCase() + op.slice(1);

/**
 * The model segments of one path node, moving `pen`, or `undefined` when the node is not
 * path data or misses a field. Nodes carry the fields of `FIELDS` (the SVG letters'
 * parameters, `x1 y1 x2 y2 x y` and arcs `rx ry rotation largeArc sweep x y`, rotation
 * in degrees); a `relative` op is measured from the current point.
 */
export function nodeSegments(node, pen) {
  const isRelative = node.op.startsWith("relative");
  const op = isRelative
    ? node.op.slice("relative".length).replace(/^./, (c) => c.toLowerCase())
    : node.op;
  const fields = FIELDS[ALIASES[op] ?? op];
  if (!fields || (op === "arcTo" && node.rect)) return undefined;
  const flags = new Set(["largeArc", "sweep"]);
  const complete = fields.every((field) =>
    flags.has(field)
      ? typeof node[field] === "boolean" ||
        node[field] === 0 ||
        node[field] === 1
      : Number.isFinite(node[field]),
  );
  if (!complete) return undefined;
  const base = isRelative ? [pen.x, pen.y] : [0, 0];
  // A horizontal or vertical line keeps the other coordinate of the current point.
  const at = (x, y) => [
    x in node ? base[0] + node[x] : pen.x,
    y in node ? base[1] + node[y] : pen.y,
  ];
  const out = shapeOf(ALIASES[op] ?? op, node, pen, at);
  if (!out.reflects) {
    delete pen.cubic;
    delete pen.quad;
  }
  return out.segments;
}

const ALIASES = {
  cubicTo: "curveTo",
  quadraticBezierTo: "quadTo",
  quadraticTo: "quadTo",
};

function shapeOf(op, node, pen, at) {
  const to = ([x, y]) => {
    pen.x = x;
    pen.y = y;
    return { x, y };
  };
  switch (op) {
    case "moveTo":
      pen.start = to(at("x", "y"));
      return { segments: [{ kind: "move", ...pen.start }] };
    case "lineTo":
    case "horizontalTo":
    case "verticalTo":
      return { segments: [{ kind: "line", ...to(at("x", "y")) }] };
    case "curveTo":
      return cubic(at("x1", "y1"), at("x2", "y2"), at("x", "y"), pen);
    case "reflectiveCurveTo":
      return cubic(
        reflected(pen, pen.cubic),
        at("x2", "y2"),
        at("x", "y"),
        pen,
      );
    case "quadTo":
      return quad(at("x1", "y1"), at("x", "y"), pen);
    case "reflectiveQuadTo":
      return quad(reflected(pen, pen.quad), at("x", "y"), pen);
    case "arcTo":
      return arc(node, at("x", "y"), pen);
    case "close":
      to([pen.start.x, pen.start.y]);
      return { segments: [{ kind: "close" }] };
    default:
      return { segments: [] };
  }
}

/** The reflection of the last control point about the current point (SVG 2 §9.3.6). */
function reflected(pen, control) {
  return control
    ? [2 * pen.x - control[0], 2 * pen.y - control[1]]
    : [pen.x, pen.y];
}

function cubic([x1, y1], [x2, y2], [x, y], pen) {
  pen.x = x;
  pen.y = y;
  pen.cubic = [x2, y2];
  delete pen.quad;
  return {
    segments: [{ kind: "cubic", x1, y1, x2, y2, x, y }],
    reflects: true,
  };
}

function quad([x1, y1], [x, y], pen) {
  pen.x = x;
  pen.y = y;
  pen.quad = [x1, y1];
  delete pen.cubic;
  return { segments: [{ kind: "quad", x1, y1, x, y }], reflects: true };
}

/**
 * An elliptical arc to an end point as the model's arc around a center, by the
 * conversion of SVG 2 Implementation Notes B.2.4 with the radius correction of B.2.5.
 */
function arc(node, [x, y], pen) {
  const from = [pen.x, pen.y];
  pen.x = x;
  pen.y = y;
  let rx = Math.abs(node.rx);
  let ry = Math.abs(node.ry);
  const degrees = node.rotation;
  const large = !!node.largeArc;
  const sweep = !!node.sweep;
  if (from[0] === x && from[1] === y) return { segments: [] };
  if (!rx || !ry) return { segments: [{ kind: "line", x, y }] };
  const phi = ((degrees % 360) * Math.PI) / 180;
  const [cos, sin] = [Math.cos(phi), Math.sin(phi)];
  const hx = (from[0] - x) / 2;
  const hy = (from[1] - y) / 2;
  const x1 = cos * hx + sin * hy;
  const y1 = -sin * hx + cos * hy;
  const lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
  if (lambda > 1) {
    rx *= Math.sqrt(lambda);
    ry *= Math.sqrt(lambda);
  }
  const top = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
  const bottom = rx * rx * y1 * y1 + ry * ry * x1 * x1;
  const root =
    (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, top / bottom));
  const cx1 = (root * rx * y1) / ry;
  const cy1 = (-root * ry * x1) / rx;
  const cx = cos * cx1 - sin * cy1 + (from[0] + x) / 2;
  const cy = sin * cx1 + cos * cy1 + (from[1] + y) / 2;
  const start = Math.atan2((y1 - cy1) / ry, (x1 - cx1) / rx);
  let delta = Math.atan2((-y1 - cy1) / ry, (-x1 - cx1) / rx) - start;
  if (sweep && delta < 0) delta += TURN;
  if (!sweep && delta > 0) delta -= TURN;
  return {
    segments: [
      {
        kind: "arc",
        cx,
        cy,
        rx,
        ry,
        rotation: phi,
        start,
        end: start + delta,
        counterclockwise: !sweep,
      },
    ],
  };
}

/** The model segments of a node list or a path string, or the reason there are none. */
export function pathDataSegments(data, pen = newPen()) {
  const nodes = typeof data === "string" ? parsePathData(data) : data;
  if (typeof nodes === "string") return nodes;
  const segments = [];
  for (const node of nodes) {
    const out = nodeSegments(node, pen);
    if (!out) return `the path node ${node.op} is not path data`;
    segments.push(...out);
  }
  return segments;
}
