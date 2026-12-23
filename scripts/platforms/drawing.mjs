// Recorded drawing calls of a native element as the model's `drawing`
// (docs/en/source-model.md, Drawings). A recorder writes one fact per call, in call order:
//   { platform, path, value }
// `path` is the API symbol; `rules/input/drawing.v1.json` names the operation it performs
// and the platform's conventions (angle unit, arc direction). `value` holds the call's
// arguments in the element's top-left, y-down space, in the drawing's units:
//   rect      { left, top, right, bottom }            point { x, y }
//   color     [r, g, b, a] (0-255) or "#rrggbb[aa]"
//   paint     { color, alpha, style: fill|stroke|fillAndStroke, strokeWidth, cap, join,
//               miter, dash: { intervals, phase }, blend, shader }
//   shader    { kind: linear, from, to, colors, stops } | { kind: radial, center, radius,
//               colors, stops } | { kind: sweep, center, colors, stops }
//   path      { fillType: nonzero|evenodd, segments: [{ op, ... }] } or
//             { fillType, data: "<SVG path data>" }; segments follow path-data.mjs;
//             paths computed from paths (boolean operations, reversed, trimmed, stroke
//             outlines) follow path-operations.mjs
// A vector image (ImageVector, VectorDrawable) is one `vectorImage` fact: vector-image.mjs.
// Points drawn by a point mode are one `points` fact: draw-points.mjs. A triangle mesh is
// one `vertices` fact: draw-vertices.mjs. A replayed graphics
// layer is one `drawLayer` fact holding its recorded facts: graphics-layer.mjs.
// Text the platform lays out (drawText, NSString draw(in:)) is a `textBox`: text-box.mjs.
// Scopes (`withSave`, `withTransform`, SwiftUI context copies, layer closures) are written
// as the facts `save` and `restore` (`path` "save" or "restore") around their calls.
// A call or value the model cannot express becomes an `unsupported` command with its name.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";
import { newPen, nodeSegments, pathDataSegments } from "./path-data.mjs";
import {
  clipCommands as shapeClip,
  shapeCommands as paintShape,
  shapeOf,
} from "./path-operations.mjs";
import { pointCommands } from "./draw-points.mjs";
import { vertexCommands } from "./draw-vertices.mjs";
import { graphicsLayerCommands } from "./graphics-layer.mjs";
import {
  layerFilters,
  maskBlurCommands,
  placeFilters,
} from "./layer-filters.mjs";
import { inverseClipCommands, placeInverseClips } from "./inverse-clip.mjs";
import { textBoxCommands } from "./text-box.mjs";
import { vectorImageCommands } from "./vector-image.mjs";

const rules = JSON.parse(
  readFileSync(
    new URL("../../rules/input/drawing.v1.json", import.meta.url),
    "utf8",
  ),
);
const schema = JSON.parse(
  readFileSync(
    new URL("../../schemas/source-model.v1.schema.json", import.meta.url),
    "utf8",
  ),
);
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const checkDrawing = ajv.getSchema(schema.$id + "#/$defs/drawing");

const TURN = 2 * Math.PI;
/** The API family that recorded the calls, from the platform and the first symbol. */
function sourceOf(platform, path) {
  if (path.startsWith("SwiftUICore.")) return "swiftui-graphics-context";
  const sources = {
    Compose: "compose-draw-scope",
    Android: "android-canvas",
    Flutter: "flutter-canvas",
    iOS: "core-graphics",
    macOS: "core-graphics",
    GTK: "gtk-snapshot",
    WinUI: "win2d",
  };
  return sources[platform] ?? "core-graphics";
}

/** The API symbol without Kotlin's mangled overload suffix and `$default`. */
export function symbol(path) {
  return path.replace(/\$default$/, "").replace(/-[A-Za-z0-9_-]{4,10}$/, "");
}

const byInput = new Map(rules.entries.map((entry) => [entry.input, entry]));
const SCOPES = { save: { op: "save" }, restore: { op: "restore" } };
export const ruleFor = (platform, path) =>
  byInput.get(`${platform}/${symbol(path)}`) ?? SCOPES[path];

const hex = (n) =>
  Math.round(Math.min(255, Math.max(0, n)))
    .toString(16)
    .padStart(2, "0");
function color(value) {
  if (
    Array.isArray(value) &&
    value.length === 4 &&
    value.every(Number.isFinite)
  )
    return "#" + value.map(hex).join("");
  if (typeof value === "string" && /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value))
    return (value.length === 7 ? value + "ff" : value).toLowerCase();
  return undefined;
}

const rad = (angle, rule) =>
  rule.angles === "degrees" ? (angle * Math.PI) / 180 : angle;
const BLENDS = new Set(schema.$defs.drawBlend.enum);

function stops(shader) {
  const colors = (shader.colors ?? []).map(color);
  if (colors.length < 2 || colors.some((c) => !c)) return undefined;
  const at = shader.stops ?? colors.map((_, k) => k / (colors.length - 1));
  if (at.length !== colors.length) return undefined;
  return colors.map((c, k) => ({ offset: at[k], color: c }));
}

/**
 * How a gradient continues past its ends, from Compose's and Flutter's tile mode or
 * SwiftUI's gradient options, or the reason it is not modeled.
 */
function spreadOf(shader) {
  const options = shader.options ?? [];
  if (options.includes("linearColor"))
    return "a gradient interpolated in linear light is not modeled";
  const mode =
    shader.tileMode ??
    (options.includes("mirror")
      ? "mirror"
      : options.includes("repeat")
        ? "repeated"
        : "clamp");
  const spread = { clamp: "pad", repeated: "repeat", mirror: "reflect" }[mode];
  return spread ?? `the ${mode} tile mode of a gradient is not modeled`;
}

/** The paint source of a paint, or the reason there is none. */
function source(paint) {
  const shader = paint.shader;
  if (!shader) {
    const c = color(paint.color ?? [0, 0, 0, 255]);
    return c
      ? { kind: "color", color: c }
      : "its color is not a recorded color";
  }
  const list = stops(shader);
  if (!list) return "its gradient colors and stops do not match";
  const spread = spreadOf(shader);
  if (!["pad", "repeat", "reflect"].includes(spread)) return spread;
  if (shader.kind === "sweep" && spread !== "pad")
    return "a sweep gradient that repeats is not modeled";
  const spreading = spread === "pad" ? {} : { spread };
  if (shader.kind === "linear")
    return {
      kind: "linearGradient",
      x0: shader.from.x,
      y0: shader.from.y,
      x1: shader.to.x,
      y1: shader.to.y,
      stops: list,
      ...spreading,
    };
  if (shader.kind === "radial") {
    const { x, y } = shader.center;
    return {
      kind: "radialGradient",
      x0: x,
      y0: y,
      r0: 0,
      x1: x,
      y1: y,
      r1: shader.radius,
      stops: list,
      ...spreading,
    };
  }
  if (shader.kind === "sweep")
    return {
      kind: "conicGradient",
      angle: 0,
      x: shader.center.x,
      y: shader.center.y,
      stops: list,
    };
  return `the shader ${shader.kind} is not modeled`;
}

function strokeOf(paint) {
  const dash = paint.dash;
  return {
    width: paint.strokeWidth ?? 0,
    cap: paint.cap ?? "butt",
    join: paint.join ?? "miter",
    miterLimit: paint.miter ?? 4,
    ...(dash ? { dash: dash.intervals, dashOffset: dash.phase ?? 0 } : {}),
  };
}

/** The commands that paint `path` with `paint`, by its style. */
function painted(path, paint = {}, fillRule = "nonzero", forceStroke = false) {
  const from = source(paint);
  if (typeof from === "string") return [unsupported("paint", from)];
  const blend = paint.blend ?? "source-over";
  if (!BLENDS.has(blend))
    return [unsupported("blend", `the blend ${blend} is not modeled`)];
  const look = { source: from, opacity: paint.alpha ?? 1, blend };
  const style = forceStroke ? "stroke" : (paint.style ?? "fill");
  const shape = (with_) => {
    const out = [];
    if (style === "fill" || style === "fillAndStroke")
      out.push({ op: "fill", path, paint: with_, fillRule });
    if (style === "stroke" || style === "fillAndStroke")
      out.push({ op: "stroke", path, paint: with_, stroke: strokeOf(paint) });
    return out;
  };
  return paint.maskFilter
    ? maskBlurCommands(paint.maskFilter, look, shape)
    : shape(look);
}

const unsupported = (name, reason) => ({ op: "unsupported", name, reason });
const box = ({ left, top, right, bottom }) => [left, top, right, bottom];

function ellipseArc(rect, start, sweep) {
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

function rectSegments(rect) {
  const [l, t, r, b] = box(rect);
  return [
    { kind: "move", x: l, y: t },
    { kind: "line", x: r, y: t },
    { kind: "line", x: r, y: b },
    { kind: "line", x: l, y: b },
    { kind: "close" },
  ];
}

function roundRectSegments(rect, rx, ry) {
  const [l, t, r, b] = box(rect);
  const x = Math.min(rx, (r - l) / 2);
  const y = Math.min(ry ?? rx, (b - t) / 2);
  const corner = (cx, cy, start) => ({
    kind: "arc",
    cx,
    cy,
    rx: x,
    ry: y,
    rotation: 0,
    start,
    end: start + TURN / 4,
    counterclockwise: false,
  });
  return [
    { kind: "move", x: l + x, y: t },
    corner(r - x, t + y, -TURN / 4),
    corner(r - x, b - y, 0),
    corner(l + x, b - y, TURN / 4),
    corner(l + x, t + y, TURN / 2),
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
  if (s.op === "addRoundRect") return roundRectSegments(s.rect, s.rx, s.ry);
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

function pathOf(value, rule) {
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

/** The 2D affine part of a 3x3 or 4x4 matrix in column-major order, without perspective. */
function affine(m) {
  if (m.length === 6) return m;
  if (m.length === 9 && m[2] === 0 && m[5] === 0 && m[8] === 1)
    return [m[0], m[1], m[3], m[4], m[6], m[7]];
  if (
    m.length === 16 &&
    m[3] === 0 &&
    m[7] === 0 &&
    m[15] === 1 &&
    m[2] === 0 &&
    m[6] === 0
  )
    return [m[0], m[1], m[4], m[5], m[12], m[13]];
  return undefined;
}

const pivoted = (matrix, px = 0, py = 0) => [
  { op: "transform", matrix: [1, 0, 0, 1, px, py] },
  { op: "transform", matrix },
  { op: "transform", matrix: [1, 0, 0, 1, -px, -py] },
];

/**
 * The commands of one fact under its rule. `layers` tracks which saves opened a layer.
 * Grouped by concept: drawing scopes, coordinate spaces, clips, shapes, and text or images.
 */
function commands(op, v, rule, layers, size) {
  return (
    scopeCommands(op, v, layers) ??
    spaceCommands(op, v, rule) ??
    clipCommands(op, v, rule) ??
    shapeCommands(op, v, rule, layers, size) ??
    contentCommands(op, v, rule, size) ?? [
      unsupported(op, "this drawing operation is not modeled"),
    ]
  );
}

function scopeCommands(op, v, layers) {
  switch (op) {
    case "save":
      layers.push(false);
      return [{ op: "save" }];
    case "saveLayer": {
      layers.push(true);
      const filters = layerFilters({
        effect: v.imageFilter,
        color: v.colorFilter,
      });
      const layer = {
        op: "beginLayer",
        opacity: v.alpha ?? 1,
        blend: v.blend ?? "source-over",
      };
      return typeof filters === "string"
        ? [unsupported("saveLayer", filters), { op: "save" }, layer]
        : [
            { op: "save" },
            filters.length ? { ...layer, localFilters: filters } : layer,
          ];
    }
    case "restore":
      if (!layers.length) return [];
      return layers.pop()
        ? [{ op: "endLayer" }, { op: "restore" }]
        : [{ op: "restore" }];
    default:
      return undefined;
  }
}

function spaceCommands(op, v, rule) {
  switch (op) {
    case "translate":
      return [{ op: "transform", matrix: [1, 0, 0, 1, v.x, v.y] }];
    case "scale":
      return pivoted([v.x, 0, 0, v.y ?? v.x, 0, 0], v.pivot?.x, v.pivot?.y);
    case "rotate": {
      const a = rad(v.angle, rule);
      return pivoted(
        [Math.cos(a), Math.sin(a), -Math.sin(a), Math.cos(a), 0, 0],
        v.pivot?.x,
        v.pivot?.y,
      );
    }
    case "skew": {
      // Android takes the tangents; Compose takes angles.
      const factor = (value) =>
        rule.angles ? Math.tan(rad(value, rule)) : value;
      return [
        { op: "transform", matrix: [1, factor(v.y), factor(v.x), 1, 0, 0] },
      ];
    }
    case "inset":
      return [
        { op: "transform", matrix: [1, 0, 0, 1, v.left ?? 0, v.top ?? 0] },
      ];
    case "concat": {
      const matrix = affine(v.matrix ?? []);
      return matrix
        ? [{ op: "transform", matrix }]
        : [unsupported("concat", "a perspective matrix is not modeled")];
    }
    default:
      return undefined;
  }
}

function clipCommands(op, v, rule) {
  switch (op) {
    case "clipRect":
    case "clipPath": {
      // Android's ClipOp.Difference and SwiftUI's inverse option keep the outside.
      const inverse =
        v.op === "difference" || (v.options ?? []).includes("inverse");
      if (!inverse && (v.op ?? "intersect") !== "intersect")
        return [unsupported(op, `the clip operation ${v.op} is not modeled`)];
      const shape =
        op === "clipRect"
          ? {
              kind: "path",
              path: { segments: rectSegments(v.rect) },
              fillRule: "nonzero",
            }
          : shapeOf(v.path, (value) => pathOf(value, rule));
      if (typeof shape === "string") return [unsupported(op, shape)];
      return inverse
        ? inverseClipCommands(shape, unsupported)
        : shapeClip(shape, unsupported);
    }
    default:
      return undefined;
  }
}

function contentCommands(op, v, rule, size) {
  switch (op) {
    case "text":
      return text(v);
    case "textBox":
      return textBoxCommands(v, { source, unsupported });
    case "points":
      return pointCommands(v, { painted, unsupported });
    case "vertices":
      return vertexCommands(v, { painted, unsupported, blends: BLENDS });
    case "drawLayer": {
      const blend = v.layer?.blendMode ?? "source-over";
      if (!BLENDS.has(blend))
        return [unsupported("drawLayer", `the blend ${blend} is not modeled`)];
      return graphicsLayerCommands(v, {
        convert: (facts) => convertFacts(facts, size),
        unsupported,
      });
    }
    case "vectorImage":
      return vectorImageCommands(v, {
        painted,
        pathOf: (value) => pathOf(value, rule),
        unsupported,
      });
    case "image":
      // SwiftUI draws a `Text` and an image with the same `draw(_:in:)`.
      if (typeof v.text === "string")
        return textBoxCommands(v, { source, unsupported });
      return [
        {
          op: "image",
          image: { kind: "asset", asset: v.asset },
          x: v.rect.left,
          y: v.rect.top,
          width: v.rect.right - v.rect.left,
          height: v.rect.bottom - v.rect.top,
          opacity: v.paint?.alpha ?? 1,
          blend: v.paint?.blend ?? "source-over",
        },
      ];
    default:
      return undefined;
  }
}

function shapeCommands(op, v, rule, layers, size) {
  switch (op) {
    case "outline": {
      const outline = v.outline ?? {};
      const kind = { rectangle: "rect", rounded: "roundRect", generic: "path" }[
        outline.kind
      ];
      return kind
        ? commands(kind, { ...outline, paint: v.paint }, rule, layers, size)
        : [unsupported("outline", "the outline kind was not recorded")];
    }
    case "rect":
      return painted({ segments: rectSegments(v.rect) }, v.paint);
    case "rectFrame": {
      // UIKit `UIRectFrame`: a frame one point wide inside the rectangle's edge, filled
      // with the current fill color and blend mode.
      const { left, top, right, bottom } = v.rect;
      const inner = {
        left: left + 1,
        top: top + 1,
        right: right - 1,
        bottom: bottom - 1,
      };
      const hollow = inner.right > inner.left && inner.bottom > inner.top;
      const segments = [
        ...rectSegments(v.rect),
        ...(hollow ? rectSegments(inner) : []),
      ];
      return painted({ segments }, { ...v.paint, style: "fill" }, "evenodd");
    }
    case "roundRect": {
      // Corners of one size; a rectangle with different corners is reported.
      const radii = v.radii ?? [{ x: v.rx, y: v.ry ?? v.rx }];
      if (radii.some((r) => r.x !== radii[0].x || r.y !== radii[0].y))
        return [
          unsupported(
            "roundRect",
            "corners of different sizes are not modeled",
          ),
        ];
      return painted(
        { segments: roundRectSegments(v.rect, radii[0].x, radii[0].y) },
        v.paint,
      );
    }
    case "oval":
      return painted(
        { segments: [ellipseArc(v.rect, 0, TURN), { kind: "close" }] },
        v.paint,
      );
    case "circle": {
      const { x, y } = v.center;
      const rect = {
        left: x - v.radius,
        top: y - v.radius,
        right: x + v.radius,
        bottom: y + v.radius,
      };
      return painted(
        { segments: [ellipseArc(rect, 0, TURN), { kind: "close" }] },
        v.paint,
      );
    }
    case "arc": {
      const arc = ellipseArc(v.rect, rad(v.start, rule), rad(v.sweep, rule));
      const segments = v.useCenter
        ? [{ kind: "move", x: arc.cx, y: arc.cy }, arc, { kind: "close" }]
        : [
            arc,
            ...((v.paint?.style ?? "fill") === "stroke"
              ? []
              : [{ kind: "close" }]),
          ];
      return painted({ segments }, v.paint);
    }
    case "line":
      return painted(
        {
          segments: [
            { kind: "move", ...v.from },
            { kind: "line", ...v.to },
          ],
        },
        v.paint,
        "nonzero",
        true,
      );
    case "path": {
      const shape = shapeOf(v.path, (value) => pathOf(value, rule));
      return typeof shape === "string"
        ? [unsupported("path", shape)]
        : paintShape(shape, v.paint, { painted, unsupported });
    }
    case "color":
      return painted(
        {
          segments: rectSegments({
            left: 0,
            top: 0,
            right: size.width,
            bottom: size.height,
          }),
        },
        { ...v.paint, color: v.color ?? v.paint?.color },
      );
    default:
      return undefined;
  }
}

function text(v) {
  const from = source(v.paint ?? {});
  if (typeof from === "string") return [unsupported("paint", from)];
  const font = v.font ?? {};
  if (!Array.isArray(font.families) || !Number.isFinite(font.size))
    return [unsupported("text", "the text's font was not recorded")];
  return [
    {
      op: "text",
      text: String(v.text),
      x: v.x,
      y: v.y,
      font: {
        families: font.families,
        size: font.size,
        weight: font.weight ?? 400,
        italic: !!font.italic,
      },
      align: v.align ?? "left",
      baseline: "alphabetic",
      rightToLeft: !!v.rightToLeft,
      paint: {
        source: from,
        opacity: v.paint?.alpha ?? 1,
        blend: v.paint?.blend ?? "source-over",
      },
      ...((v.paint?.style ?? "fill") === "stroke"
        ? { stroke: strokeOf(v.paint) }
        : {}),
    },
  ];
}

/** The commands of recorded facts, with every save left open restored at the end. */
function convertFacts(facts, size) {
  const layers = [];
  const out = [];
  for (const fact of facts) {
    const rule = ruleFor(fact.platform, fact.path);
    if (!rule) {
      out.push(unsupported(symbol(fact.path), "this API has no drawing rule"));
      continue;
    }
    out.push(...commands(rule.op, fact.value ?? {}, rule, layers, size));
  }
  while (layers.length)
    out.push(
      ...(layers.pop()
        ? [{ op: "endLayer" }, { op: "restore" }]
        : [{ op: "restore" }]),
    );
  return out;
}

/** The drawing of an element's recorded calls, `width` by `height` units. */
export function convertDrawing(facts, { width, height }) {
  if (!Array.isArray(facts) || !facts.length)
    throw new Error("Expected recorded drawing facts");
  const first =
    facts.find((fact) =>
      byInput.has(`${fact.platform}/${symbol(fact.path)}`),
    ) ?? facts[0];
  const out = convertFacts(facts, { width, height });
  const drawing = {
    source: sourceOf(first.platform, symbol(first.path)),
    width,
    height,
    commands: placeInverseClips(placeFilters(out), { width, height }),
  };
  if (!checkDrawing(drawing))
    throw new Error(ajv.errorsText(checkDrawing.errors));
  return drawing;
}

if (
  process.argv[1] &&
  pathToFileURL(process.argv[1]).href === import.meta.url
) {
  const { facts, width, height } = JSON.parse(readFileSync(0, "utf8"));
  console.log(JSON.stringify(convertDrawing(facts, { width, height })));
}
