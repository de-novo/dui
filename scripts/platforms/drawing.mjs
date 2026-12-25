// Recorded drawing calls of a native element as the model's `drawing`
// (docs/en/source-model.md, Drawings). A recorder writes one fact per call, in call order:
//   { platform, path, value }
// `path` is the API symbol; `rules/input/drawing.v1.json` names the operation it performs
// and the platform's conventions (angle unit, arc direction, a blend mode of its own). `value` holds the call's
// arguments in the element's top-left, y-down space, in the drawing's units:
//   rect      { left, top, right, bottom }            point { x, y }
//   color     [r, g, b, a] (0-255) or "#rrggbb[aa]"
//   paint     { color, alpha, style: fill|stroke|fillAndStroke, strokeWidth, cap, join,
//               miter, dash: { intervals, phase }, pathEffect (path-effects.mjs), blend,
//               shader, antialias, dither (paint-source.mjs) }
//   shader    { kind: linear, from, to, colors, stops } | { kind: radial, center, radius,
//               colors, stops } | { kind: sweep, center, colors, stops }
//   path      { fillType: nonzero|evenodd, segments: [{ op, ... }] } or
//             { fillType, data: "<SVG path data>" }; segments follow the Rust path reader;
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
import { bounded } from "./bounded-operators.mjs";
import { particleCommands } from "./drawn-particles.mjs";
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
import { glyphRunCommands } from "./glyph-runs.mjs";
import { textBoxCommands } from "./text-box.mjs";
import { modelPaint, solidColor } from "./paint-source.mjs";
import {
  TURN,
  withGeometry,
  ellipseArc,
  pathOf,
  rad,
  rectSegments,
  roundBox,
} from "../../adapters/native-map/rust.mts";
import { affine, flat, placeProjections } from "./layer-projection.mjs";
import { imageCommands, patternCommands } from "./image-commands.mjs";
import { effectOf } from "./path-effects.mjs";
import { shadowCommands } from "./shadow-painters.mjs";
import { filterCommands } from "./swiftui-filters.mjs";
import { placeContext } from "./context-filters.mjs";
import { contentCommands, placeContent } from "./content-commands.mjs";
import { keptByFormat } from "./contents-format.mjs";
import { placeWholeFills } from "./command-space.mjs";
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
// Facts a recorder writes that no single API names: the scopes around calls, and a picture
// that is part of another.
const OWN = {
  save: { op: "save" },
  restore: { op: "restore" },
  "dui.picture": { op: "image" },
};
export const ruleFor = (platform, path) =>
  byInput.get(`${platform}/${symbol(path)}`) ?? OWN[path];

const BLENDS = new Set(schema.$defs.drawBlend.enum);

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

/** The recorded drawing of a picture as a drawing of its own. */
const nested = ({ facts, width, height, source }) =>
  convertDrawing(facts, { width, height, source });

/** The model paint of a recorded paint, or the reason there is none. */
function paintOf(paint) {
  const blend = paint.blend ?? "source-over";
  if (!BLENDS.has(blend)) return `the blend ${blend} is not modeled`;
  return modelPaint(paint, { nested, blends: BLENDS });
}

/** The commands that paint `path` with `paint`, by its style. */
function painted(path, paint = {}, fillRule = "nonzero", forceStroke = false) {
  if (paint.pathEffect) return effected(path, paint, forceStroke);
  const style = forceStroke ? "stroke" : (paint.style ?? "fill");
  const shape = (with_) => {
    const out = [];
    if (style === "fill" || style === "fillAndStroke")
      out.push({ op: "fill", path, paint: with_, fillRule });
    if (style === "stroke" || style === "fillAndStroke")
      out.push({ op: "stroke", path, paint: with_, stroke: strokeOf(paint) });
    return out;
  };
  const look = paintOf(paint);
  if (typeof look === "string") return [unsupported("paint", look)];
  return paint.maskFilter
    ? maskBlurCommands(paint.maskFilter, look, shape)
    : shape(look);
}

/** The commands that paint what the paint's path effect makes of `path`. */
function effected(path, paint, forceStroke) {
  const { pathEffect, ...rest } = paint;
  const made = effectOf(path.segments, pathEffect, (value) =>
    pathOf(value, {}),
  );
  if (typeof made === "string") return [unsupported("pathEffect", made)];
  const { segments, dash, filled } = made;
  const style = filled ? { style: "fill" } : {};
  return painted(
    { segments },
    { ...rest, ...(dash ? { dash } : {}), ...style },
    "nonzero",
    forceStroke && !filled,
  );
}

const unsupported = (name, reason) => ({ op: "unsupported", name, reason });

const pivoted = (matrix, px = 0, py = 0) => [
  { op: "transform", matrix: [1, 0, 0, 1, px, py] },
  { op: "transform", matrix },
  { op: "transform", matrix: [1, 0, 0, 1, -px, -py] },
];

/**
 * The commands of one fact under its rule. `scopes` holds what closes each open scope.
 * Grouped by concept: drawing scopes, coordinate spaces, clips, shapes, the element's
 * content, and text or images.
 */
function commands(op, v, rule, scopes, size) {
  return (
    scopeCommands(op, v, scopes) ??
    spaceCommands(op, v, rule, scopes) ??
    clipCommands(op, v, rule, size) ??
    paintedShape(op, v, rule, scopes, size) ??
    contentCommands(op, v, {
      convert: (facts) => convertFacts(facts, size),
      painted,
      unsupported,
    }) ??
    layerCommands(op, v, size) ??
    keptWithin(pictureCommands(op, v, rule) ?? textCommands(op, v)) ?? [
      unsupported(op, "this drawing operation is not modeled"),
    ]
  );
}

const RESTORE = { op: "restore" };
const END_LAYER = { op: "endLayer" };

/** What closes the scope around the calls, in `scopes`; the first entry is the drawing's. */
function scopeCommands(op, v, scopes) {
  switch (op) {
    case "save":
      scopes.push([RESTORE]);
      return [{ op: "save" }];
    case "saveLayer":
      scopes.push([END_LAYER, RESTORE]);
      return savedLayer(v);
    case "restore":
      return scopes.length > 1 ? scopes.pop() : [];
    case "addFilter":
      return filterCommands(v, { unsupported });
    case "dropShadow":
    case "innerShadow":
      return shadowCommands(v, op === "innerShadow", {
        paintOf,
        pathOf: (value) => pathOf(value, {}),
        unsupported,
      });
    case "colorMode":
      // Reads as a property of the whole drawing (convertDrawing).
      return v.holdsContent ? [{ op: "content" }] : [];
    case "contentsFormat":
      return [];
    default:
      return undefined;
  }
}

function savedLayer(v) {
  const filters = layerFilters({ effect: v.imageFilter, color: v.colorFilter });
  const layer = {
    op: "beginLayer",
    opacity: v.alpha ?? 1,
    blend: v.blend ?? "source-over",
  };
  if (typeof filters === "string")
    return [unsupported("saveLayer", filters), { op: "save" }, layer];
  return [
    { op: "save" },
    filters.length ? { ...layer, localFilters: filters } : layer,
  ];
}

function spaceCommands(op, v, rule, scopes) {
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
      const matrix = flat(v.matrix);
      if (!matrix)
        return [unsupported("concat", "the matrix was not recorded")];
      const plain = affine(matrix);
      if (plain) return [{ op: "transform", matrix: plain }];
      // What follows in this scope is a layer seen through the matrix.
      scopes.at(-1).unshift(END_LAYER);
      return [
        {
          op: "beginLayer",
          opacity: 1,
          blend: "source-over",
          localProjection: matrix,
        },
      ];
    }
    default:
      return undefined;
  }
}

function clipCommands(op, v, rule, size) {
  switch (op) {
    case "clipToLayer":
      return [
        {
          op: "contextMask",
          commands: convertFacts(v.facts ?? [], size),
          opacity: v.opacity ?? 1,
          inverse: (v.options ?? []).includes("inverse"),
        },
      ];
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

/** The commands of a graphics layer that is drawn as one. */
function layerCommands(op, v, size) {
  if (op !== "drawLayer") return undefined;
  const blend = v.layer?.blendMode ?? "source-over";
  if (!BLENDS.has(blend))
    return [unsupported("drawLayer", `the blend ${blend} is not modeled`)];
  return graphicsLayerCommands(v, {
    convert: (facts) => convertFacts(facts, size),
    unsupported,
  });
}

function pictureCommands(op, v, rule) {
  switch (op) {
    case "points":
      return pointCommands(v, { painted, unsupported });
    case "vertices":
      return vertexCommands(v, { painted, unsupported, blends: BLENDS });
    case "vectorImage":
      return vectorImageCommands(v, {
        painted,
        pathOf: (value) => pathOf(value, rule),
        unsupported,
      });
    case "image":
      // SwiftUI draws a `Text` and an image with the same `draw(_:in:)`.
      if (typeof v.text === "string")
        return textBoxCommands(v, { paintOf, strokeOf, unsupported });
      return imageCommands(v, { nested, blends: BLENDS, unsupported });
    case "particles":
      return particleCommands(v, {
        image: (value) => imageCommands(value, { nested, blends: BLENDS, unsupported }),
        painted,
        unsupported,
      });
    case "pattern":
      return patternCommands(v, { nested, blends: BLENDS, unsupported });
    default:
      return undefined;
  }
}

function textCommands(op, v) {
  switch (op) {
    case "text":
      return text(v);
    case "textBox":
      return textBoxCommands(v, { paintOf, strokeOf, unsupported });
    case "glyphs":
      return glyphRunCommands(v, {
        text,
        image: (one) =>
          imageCommands(one, { nested, blends: BLENDS, unsupported }),
        rect: (one) => painted({ segments: rectSegments(one.rect) }, one.paint),
        unsupported,
      });
    default:
      return undefined;
  }
}

/** The commands of a call that paints a shape, with the blend that the call itself names. */
function paintedShape(op, v, rule, scopes, size) {
  const { blend } = rule;
  const given = blend ? { ...v, paint: { ...v.paint, blend } } : v;
  return keptWithin(shapeCommands(op, given, rule, scopes, size));
}

const keptWithin = (commands) => commands && bounded(commands, unsupported);

function shapeCommands(op, v, rule, scopes, size) {
  switch (op) {
    case "outline": {
      const outline = v.outline ?? {};
      const kind = { rectangle: "rect", rounded: "roundRect", generic: "path" }[
        outline.kind
      ];
      return kind
        ? commands(kind, { ...outline, paint: v.paint }, rule, scopes, size)
        : [unsupported("outline", "the outline kind was not recorded")];
    }
    case "rect":
      return painted({ segments: rectSegments(v.rect) }, v.paint);
    case "rectFrame": {
      // UIKit `UIRectFrame`: a frame inside the rectangle's edge, one point wide where the
      // call names no width, in the current stroke color and blend mode.
      const { left, top, right, bottom } = v.rect;
      const width = v.width ?? 1;
      const inner = {
        left: left + width,
        top: top + width,
        right: right - width,
        bottom: bottom - width,
      };
      const hollow = inner.right > inner.left && inner.bottom > inner.top;
      const segments = [
        ...rectSegments(v.rect),
        ...(hollow ? rectSegments(inner) : []),
      ];
      return painted({ segments }, { ...v.paint, style: "fill" }, "evenodd");
    }
    case "roundRect": {
      return painted({ segments: roundBox(v) }, v.paint);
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
    case "strokePath":
      return shapeCommands("path", { ...v, paint: { ...v.paint, style: "stroke" } }, rule, scopes, size);
    case "path": {
      // The outlines of a part of a text (Compose `fillPathForRange`).
      if (v.path?.textRange)
        return textCommands("textBox", { ...v.path.textRange, paint: v.paint });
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
  const paint = paintOf(v.paint ?? {});
  if (typeof paint === "string") return [unsupported("paint", paint)];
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
      paint,
      ...((v.options ?? []).includes("disablesSubpixelQuantization")
        ? { exactPositions: true }
        : {}),
      ...((v.paint?.style ?? "fill") === "stroke"
        ? { stroke: strokeOf(v.paint) }
        : {}),
    },
  ];
}

/** The commands of recorded facts, with every scope left open closed at the end. */
function convertFacts(facts, size) {
  const entries = facts.map((fact) => [ruleFor(fact.platform, fact.path), fact.value]);
  return withGeometry(entries, solidColor, () => commandsFor(facts, size));
}

function commandsFor(facts, size) {
  const scopes = [[]];
  const out = [];
  for (const fact of facts) {
    const rule = ruleFor(fact.platform, fact.path);
    if (!rule) {
      out.push(unsupported(symbol(fact.path), "this API has no drawing rule"));
      continue;
    }
    out.push(...commands(rule.op, fact.value ?? {}, rule, scopes, size));
  }
  return [...out, ...scopes.reverse().flat()];
}

/** What depends on the finished list: the content, the state and the space of commands. */
function placeAll(commands, size) {
  const layered = placeContext(placeContent(commands));
  const filtered = placeFilters(placeProjections(layered), size);
  return placeWholeFills(placeInverseClips(filtered, size), size);
}

/** The space the drawing mixes its colors in, from the color mode of its canvas. */
function colorSpaceOf(facts) {
  const mode = facts.find(
    (fact) => ruleFor(fact.platform, fact.path)?.op === "colorMode",
  )?.value?.mode;
  return ["linear", "extendedLinear"].includes(mode)
    ? { colorSpace: "srgb-linear" }
    : {};
}

/**
 * The drawing of an element's recorded calls, `width` by `height` units. `source` is the
 * platform of a drawing whose facts name none.
 */
export function convertDrawing(facts, { width, height, source }) {
  if (!Array.isArray(facts) || !facts.length)
    throw new Error("Expected recorded drawing facts");
  const first =
    facts.find((fact) =>
      byInput.has(`${fact.platform}/${symbol(fact.path)}`),
    ) ?? facts[0];
  const size = { width, height };
  const drawing = {
    source: sourceOf(first.platform ?? source, symbol(first.path)),
    width,
    height,
    commands: keptByFormat(placeAll(convertFacts(facts, size), size), facts),
    ...colorSpaceOf(facts),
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
