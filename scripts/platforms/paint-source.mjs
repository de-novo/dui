// What a recorded paint puts on the pixels, as the model's paint (docs/en/source-model.md,
// Drawings). A paint's `shader` is one of
//   { kind: linear, from, to, colors, stops } | { kind: radial, center, radius, colors,
//     stops } | { kind: sweep, center, colors, stops }, with a `tileMode` (Compose,
//     Flutter) or `options` (SwiftUI `GradientOptions`). A SwiftUI radial gradient has a
//     `startRadius`, a conic one the `angle` it starts at, in radians.
//   { kind: image, image: <picture>, tileX, tileY, matrix, filterQuality }
//                                        Compose and Android `ImageShader`, `BitmapShader`
//   { kind: tiledImage, image: <picture>, origin, unitRect, scale }
//                                        SwiftUI `Shading.tiledImage`, whose `sourceRect`
//                                        is a part of the image from 0 to 1
//   { kind: composite, dst, src, blend }  Compose `CompositeShader`, Android `ComposeShader`
//   { kind: mesh, ... }                   SwiftUI `MeshGradient`: mesh-gradient.mjs
//   { kind: triangles, points: [[x, y]], colors, triangles: [[a, b, c]] }
//                                        `drawVertices`: draw-vertices.mjs
//   { kind: backdrop }                    SwiftUI `Shading.backdrop`
// A <picture> is { asset } | { element } | { drawing: { facts, width, height } } |
// { atlas: { width, height, sprites: [{ rect, ...<picture> }] } }, with its
// size { width, height } in the units it is drawn in where the call depends on it.
// `antialias` and `dither` are the paint's settings of the same names.

import { color } from "../../adapters/native-map/rust.mts";
import { meshSource } from "../../adapters/native-map/drawing.mts";

const TILES = {
  clamp: "pad",
  repeated: "repeat",
  mirror: "reflect",
  decal: "decal",
};
const FILTERS = new Set(["none", "low", "medium", "high"]);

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
  const mode =
    shader.tileMode ??
    (options.includes("mirror") ? "mirror" : options.includes("repeat") ? "repeated" : "clamp");
  return TILES[mode];
}

function gradient(shader) {
  const list = stops(shader);
  if (!list) return "its gradient colors and stops do not match";
  const spread = spreadOf(shader);
  if (!spread) return `the ${shader.tileMode} tile mode of a gradient is not modeled`;
  if (shader.kind === "sweep" && spread !== "pad")
    return "a sweep gradient that repeats is not modeled";
  const more = {
    stops: list,
    ...(spread === "pad" ? {} : { spread }),
    ...((shader.options ?? []).includes("linearColor") ? { colorSpace: "srgb-linear" } : {}),
  };
  if (shader.kind === "linear")
    return {
      kind: "linearGradient",
      x0: shader.from.x,
      y0: shader.from.y,
      x1: shader.to.x,
      y1: shader.to.y,
      ...more,
    };
  const { x, y } = shader.center;
  return shader.kind === "radial"
    ? {
        kind: "radialGradient",
        x0: x,
        y0: y,
        r0: shader.startRadius ?? 0,
        x1: x,
        y1: y,
        r1: shader.radius,
        ...more,
      }
    : { kind: "conicGradient", angle: shader.angle ?? 0, x, y, ...more };
}

/** The interpolation of a filter quality as the model names it, when it is not the default. */
export function interpolation(quality) {
  if (quality === undefined || quality === "low") return {};
  if (!FILTERS.has(quality)) return undefined;
  return { interpolation: quality };
}

/**
 * A Compose `TextureAtlas` as one drawing: every sprite where it was packed. Sprites do not
 * reach past their bounds. A sprite added as an image fills its bounds; one added by its
 * drawing (`addSprite`) is that drawing at the scale of its bounds.
 */
function atlas({ atlas: { width, height, sprites } }, nested) {
  const facts = (sprites ?? []).map(({ rect, ...picture }) => ({
    path: "dui.picture",
    value: { ...picture, rect },
  }));
  return nested({ facts, width, height, source: "Compose" });
}

/** The model's name of a picture, or the reason there is none. */
export function pictureOf(value, nested) {
  if (typeof value?.asset === "string") return { kind: "asset", asset: value.asset };
  if (typeof value?.element === "string") return { kind: "element", element: value.element };
  if (value?.drawing) {
    const { pixelsPerUnit } = value.drawing;
    return { kind: "drawing", drawing: nested(value.drawing), ...(pixelsPerUnit ? { pixelsPerUnit } : {}) };
  }
  if (value?.atlas) return { kind: "drawing", drawing: atlas(value, nested) };
  return "the picture was not recorded";
}

function imageShader(shader, nested) {
  const image = pictureOf(shader.image, nested);
  if (typeof image === "string") return image;
  const [tileX, tileY] = [shader.tileX, shader.tileY].map((mode) => TILES[mode ?? "clamp"]);
  if (!tileX || !tileY) return "the tile mode of an image is not modeled";
  const quality = interpolation(shader.filterQuality);
  if (!quality) return `the filter quality ${shader.filterQuality} is not modeled`;
  return {
    kind: "image",
    image,
    x: 0,
    y: 0,
    ...(shader.matrix ? { matrix: shader.matrix } : {}),
    tileX,
    tileY,
    ...quality,
  };
}

/**
 * SwiftUI's tiled image. Measured on macOS 26 (docs/en/source-model.md, Drawings): the
 * origin is where the corner of the whole image would lie in the drawing, and the part
 * that is tiled keeps its own place in it.
 */
function tiledImage(shader, nested) {
  const image = pictureOf(shader.image, nested);
  if (typeof image === "string") return image;
  const size = shader.image.size;
  if (!size) return "the size of a tiled image was not recorded";
  const part = shader.unitRect ?? { left: 0, top: 0, right: 1, bottom: 1 };
  const scale = shader.scale ?? 1;
  const pixels = shader.image.scale ?? 1;
  const [width, height] = [
    (part.right - part.left) * size.width,
    (part.bottom - part.top) * size.height,
  ];
  return {
    kind: "image",
    image,
    x: (shader.origin?.x ?? 0) + part.left * size.width * scale,
    y: (shader.origin?.y ?? 0) + part.top * size.height * scale,
    width: width * scale,
    height: height * scale,
    sourceRect: [
      part.left * size.width * pixels,
      part.top * size.height * pixels,
      width * pixels,
      height * pixels,
    ],
    tileX: "repeat",
    tileY: "repeat",
  };
}

export const solidColor = (paint = {}) => paint.shader ? undefined : (paint.color ?? [0, 0, 0, 255]);

/**
 * The paint source of a paint, or the reason there is none. `nested` converts the recorded
 * drawing of a picture and `blends` are the blend modes of the model.
 */
export function paintSource(paint, { nested, blends }) {
  const shader = paint.shader;
  if (!shader) {
    const c = color(solidColor(paint));
    return c ? { kind: "color", color: c } : "its color is not a recorded color";
  }
  switch (shader.kind) {
    case "linear":
    case "radial":
    case "sweep":
      return gradient(shader);
    case "image":
      return imageShader(shader, nested);
    case "tiledImage":
      return tiledImage(shader, nested);
    case "mesh":
      return meshSource(shader);
    case "triangles": {
      const { points, triangles } = shader;
      return { kind: "mesh", points, colors: shader.colors.map(color), triangles };
    }
    case "backdrop":
      return { kind: "backdrop" };
    case "composite": {
      if (!blends.has(shader.blend)) return `the blend ${shader.blend} is not modeled`;
      const [destination, source] = [shader.dst, shader.src].map((inner) =>
        paintSource({ shader: inner }, { nested, blends }),
      );
      for (const part of [destination, source]) if (typeof part === "string") return part;
      return { kind: "composite", destination, source, blend: shader.blend };
    }
    default:
      return `the shader ${shader.kind} is not modeled`;
  }
}

/** The model paint of a recorded paint, or the reason there is none. */
export function modelPaint(paint, context) {
  const source = paintSource(paint, context);
  if (typeof source === "string") return source;
  return {
    source,
    opacity: paint.alpha ?? 1,
    blend: paint.blend ?? "source-over",
    ...(paint.antialias === false ? { antialias: false } : {}),
    ...(paint.dither ? { dither: true } : {}),
  };
}
