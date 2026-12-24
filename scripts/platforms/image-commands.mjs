// Pictures drawn by a call: Compose `drawImage` and `drawImageRect`, UIKit `UIImage.draw`
// and `drawAsPattern(in:)`, and SwiftUI's `draw` of an `Image`, a `ResolvedImage` or a
// `ResolvedSymbol`. The recorder writes
//   { asset | element | drawing | atlas, size, scale, rect | point, anchor: { x, y } (unit
//     point, default top left), sourceRect, shading, style: { eoFill, antialiased },
//     paint: { alpha, blend, filterQuality } }
// `asset` is an archive asset, `element` a child of the element (a SwiftUI symbol is a view
// of the canvas), `drawing` recorded facts of their own ({ facts, width, height, and
// `pixelsPerUnit` where the application made an image of them once }), and
// `atlas` a Compose `TextureAtlas`: { width, height, sprites: [{ rect, ...a picture or
// facts }] }, whose sprites are drawn where they were packed; drawing a sprite is drawing
// the atlas with the sprite's `sourceRect`. `scale` is an asset's pixels in a unit.
// `shading` is a paint that replaces the colors of the picture and keeps its alpha.
import { interpolation, modelPaint, pictureOf } from "./paint-source.mjs";
import { rectSegments } from "../../adapters/native-map/drawn-shapes.mjs";

const rectangle = ({ left, top, right, bottom }) => [
  left,
  top,
  right - left,
  bottom - top,
];

const finite = (values) => values.every(Number.isFinite);

/** Where a picture stands, or undefined when neither a rectangle nor a point is known. */
function placed(v) {
  if (v.rect) {
    const [x, y, width, height] = rectangle(v.rect);
    return finite([x, y, width, height]) ? { x, y, width, height } : undefined;
  }
  if (!v.point || !finite([v.point.x, v.point.y])) return undefined;
  const anchor = [v.anchor?.x ?? 0, v.anchor?.y ?? 0];
  return {
    x: v.point.x,
    y: v.point.y,
    ...(v.size ? { width: v.size.width, height: v.size.height } : {}),
    ...(anchor.some(Boolean) ? { anchor } : {}),
  };
}

/** The commands that draw a picture. `context` is the drawing converter's. */
export function imageCommands(v, context) {
  const { unsupported, nested } = context;
  const refuse = (reason) => [unsupported("image", reason)];
  const image = pictureOf(v, nested);
  if (typeof image === "string") return refuse(image);
  const place = placed(v);
  if (!place)
    return refuse("the picture's rectangle or point was not recorded");
  const quality = interpolation(v.paint?.filterQuality);
  if (!quality)
    return refuse(`the filter quality ${v.paint.filterQuality} is not modeled`);
  const how = {
    ...(v.sourceRect ? { sourceRect: rectangle(v.sourceRect) } : {}),
    ...(v.scale && v.scale !== 1 ? { pixelsPerUnit: v.scale } : {}),
    ...quality,
  };
  const look = {
    opacity: v.paint?.alpha ?? 1,
    blend: v.paint?.blend ?? "source-over",
  };
  if (v.style?.antialiased === false)
    return hardEdged(image, place, how, look, refuse);
  const draw = (with_) => ({ op: "image", image, ...place, ...how, ...with_ });
  return v.shading ? shaded(v, draw, look, context) : [draw(look)];
}

/** A picture with edges that are not smoothed: its rectangle filled with it. */
function hardEdged(image, place, how, look, refuse) {
  const { x, y, width, height, anchor = [0, 0] } = place;
  if (width === undefined)
    return refuse("the size of a picture with hard edges was not recorded");
  const [left, top] = [x - anchor[0] * width, y - anchor[1] * height];
  const rect = { left, top, right: left + width, bottom: top + height };
  const source = {
    kind: "image",
    image,
    x: left,
    y: top,
    width,
    height,
    ...how,
    tileX: "pad",
    tileY: "pad",
  };
  return [
    {
      op: "fill",
      path: { segments: rectSegments(rect) },
      paint: { source, ...look, antialias: false },
      fillRule: "nonzero",
    },
  ];
}

/** The picture's alpha in the colors of a shading. */
function shaded(v, draw, look, context) {
  const paint = modelPaint({ ...v.shading, blend: "source-in" }, context);
  if (typeof paint === "string") return [context.unsupported("paint", paint)];
  return [
    { op: "beginLayer", ...look },
    draw({ opacity: 1, blend: "source-over" }),
    { op: "fill", paint, fillRule: "nonzero", wholeDrawing: true },
    { op: "endLayer" },
  ];
}

/**
 * A rectangle filled with copies of a picture (UIKit `drawAsPattern(in:)`). Measured under Mac
 * Catalyst (rules/controls/measured/uikit-drawing.v1.json): the copies start at the origin of
 * the context, not of the rectangle, and no transform moves or scales them.
 */
export function patternCommands(v, context) {
  const { alpha, blend } = v.paint ?? {};
  const shader = { kind: "tiledImage", image: v };
  const paint = modelPaint({ shader, alpha, blend }, context);
  if (typeof paint === "string") return [context.unsupported("paint", paint)];
  const path = { segments: rectSegments(v.rect) };
  return [
    { op: "save" },
    { op: "clip", path, fillRule: "nonzero" },
    { op: "setTransform", matrix: [1, 0, 0, 1, 0, 0] },
    { op: "fill", paint, fillRule: "nonzero", wholeDrawing: true },
    { op: "restore" },
  ];
}
