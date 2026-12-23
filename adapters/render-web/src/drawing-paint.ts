// Also embedded as standalone functions in render-page's classic script.
import { drawingGradient } from "./drawing-gradient.js";
import { drawingMesh } from "./drawing-mesh.js";
import {
  drawingPattern,
  drawingPictureRect,
  drawingSmoothing,
  type DrawingPicture,
} from "./drawing-picture.js";
import { drawingLine, drawingTextBox } from "./drawing-text.js";

type Json = Record<string, any>;

/// What the paints of a drawing read besides their own data.
export type DrawingTools = {
  doc: Document;
  /// The space the canvas mixes colors in.
  space: string;
  picture(image: Json, scale: number): DrawingPicture | undefined;
  /// A bitmap like the one drawn on.
  blank(): CanvasRenderingContext2D;
  /// What the open layers show so far.
  held(): HTMLCanvasElement;
};

/// The path of a drawing as the browser's own.
export function drawingPath(data: Json): Path2D {
  const out = new Path2D();
  for (const s of data?.segments ?? []) {
    if (s.kind === "move") out.moveTo(s.x, s.y);
    else if (s.kind === "line") out.lineTo(s.x, s.y);
    else if (s.kind === "quad") out.quadraticCurveTo(s.x1, s.y1, s.x, s.y);
    else if (s.kind === "cubic") out.bezierCurveTo(s.x1, s.y1, s.x2, s.y2, s.x, s.y);
    else if (s.kind === "arc")
      out.ellipse(s.cx, s.cy, s.rx, s.ry, s.rotation, s.start, s.end, s.counterclockwise);
    else if (s.kind === "close") out.closePath();
  }
  return out;
}

/// Paints the whole bitmap in the fill style of the canvas, which keeps the transform the
/// style is made for.
export function drawingFlood(ctx: CanvasRenderingContext2D): void {
  const back = ctx.getTransform().inverse();
  const { width, height } = ctx.canvas;
  ctx.beginPath();
  for (const [x, y] of [
    [-1, -1],
    [width + 1, -1],
    [width + 1, height + 1],
    [-1, height + 1],
  ]) {
    const point = back.transformPoint({ x: x!, y: y! });
    ctx.lineTo(point.x, point.y);
  }
  ctx.fill();
}

/// The style a paint source is on a canvas, under its transform of the moment.
export function drawingStyle(
  ctx: CanvasRenderingContext2D,
  data: Json,
  tools: DrawingTools,
): string | CanvasGradient | CanvasPattern {
  if (data.kind === "color") return data.color;
  // A bitmap as large as the canvas, pixel on pixel.
  const inPlace = (bitmap: HTMLCanvasElement) => {
    const pattern = ctx.createPattern(bitmap, "no-repeat");
    if (!pattern) throw new Error("no pattern");
    pattern.setTransform(ctx.getTransform().inverse());
    return pattern;
  };
  if (data.kind === "backdrop") return inPlace(tools.held());
  if (data.kind === "mesh") {
    const mesh = tools.blank();
    drawingMesh(mesh, data, ctx.getTransform());
    return inPlace(mesh.canvas);
  }
  // Reported with the element: no canvas style holds colors on a bent grid.
  if (data.kind === "meshGradient") return "transparent";
  if (data.kind === "composite") {
    const mixed = tools.blank();
    for (const [source, blend] of [
      [data.destination, "source-over"],
      [data.source, data.blend],
    ]) {
      const one = tools.blank();
      one.setTransform(ctx.getTransform());
      one.fillStyle = drawingStyle(one, source, tools);
      drawingFlood(one);
      drawingBlended(mixed, blend, (onto) => onto.drawImage(one.canvas, 0, 0));
    }
    return inPlace(mixed.canvas);
  }
  if (data.kind === "image") {
    const own = ctx.getTransform().multiply(new DOMMatrix(data.matrix ?? [1, 0, 0, 1, 0, 0]));
    const picture = tools.picture(
      data.image,
      Math.max(Math.hypot(own.a, own.b), Math.hypot(own.c, own.d)),
    );
    if (!picture) return "transparent";
    drawingSmoothing(ctx, data.interpolation);
    return drawingPattern(tools.doc, ctx, data, picture) ?? "transparent";
  }
  return drawingGradient(ctx, data, tools.space);
}

/// Sets the pen of a stroke.
export function drawingPen(ctx: CanvasRenderingContext2D, data: Json): void {
  ctx.lineWidth = data.width;
  ctx.lineCap = data.cap;
  ctx.lineJoin = data.join;
  ctx.miterLimit = data.miterLimit;
  ctx.setLineDash(data.dash ?? []);
  ctx.lineDashOffset = data.dashOffset ?? 0;
}

/// Paints the shape of a fill, stroke or text command in the styles of the canvas.
export function drawingShape(ctx: CanvasRenderingContext2D, c: Json, tools: DrawingTools): void {
  if (c.stroke) drawingPen(ctx, c.stroke);
  if (c.op === "fill") ctx.fill(drawingPath(c.path), c.fillRule);
  else if (c.op === "stroke") ctx.stroke(drawingPath(c.path));
  else if (c.op === "text") drawingLine(ctx, c);
  else drawingTextBox(tools.doc, ctx, c);
}

/// The pixels whose centers are inside the shape of a command, whole. Text has no path here,
/// so its pixels are those covered by half or more.
export function drawingHardShape(
  ctx: CanvasRenderingContext2D,
  c: Json,
  tools: DrawingTools,
): HTMLCanvasElement {
  const mask = tools.blank();
  const { width, height } = mask.canvas;
  mask.setTransform(ctx.getTransform());
  mask.fillStyle = mask.strokeStyle = "#000";
  if (c.op === "text" || c.op === "textBox") drawingShape(mask, c, tools);
  const pixels = mask.getImageData(0, 0, width, height);
  const path = c.path ? drawingPath(c.path) : undefined;
  if (c.stroke) drawingPen(mask, c.stroke);
  for (let at = 0; at < width * height; at += 1) {
    const [x, y] = [(at % width) + 0.5, Math.floor(at / width) + 0.5];
    const inside = !path
      ? pixels.data[4 * at + 3]! >= 128
      : c.op === "fill"
        ? mask.isPointInPath(path, x, y, c.fillRule)
        : mask.isPointInStroke(path, x, y);
    pixels.data[4 * at + 3] = inside ? 255 : 0;
  }
  mask.putImageData(pixels, 0, 0);
  // Colored in place, so that the source keeps the transform of the command.
  mask.globalCompositeOperation = "source-in";
  mask.fillStyle = drawingStyle(mask, c.paint.source, tools);
  drawingFlood(mask);
  return mask.canvas;
}

/// Draws with a blend of the model. Canvas has no `modulate`: what `draw` paints is multiplied
/// into the pixels of the canvas, inside its clip.
export function drawingBlended(
  ctx: CanvasRenderingContext2D,
  blend: string,
  draw: (onto: CanvasRenderingContext2D) => void,
): void {
  if (blend !== "modulate") {
    ctx.globalCompositeOperation = blend as GlobalCompositeOperation;
    draw(ctx);
    return;
  }
  const { width, height } = ctx.canvas;
  const canvas = ctx.canvas.ownerDocument.createElement("canvas");
  [canvas.width, canvas.height] = [width, height];
  const one = canvas.getContext("2d", ctx.getContextAttributes());
  if (!one) throw new Error("no canvas");
  one.setTransform(ctx.getTransform());
  one.globalAlpha = ctx.globalAlpha;
  draw(one);
  const [by, pixels] = [one, ctx].map((from) => from.getImageData(0, 0, width, height)) as [
    ImageData,
    ImageData,
  ];
  for (let at = 0; at < by.data.length; at += 1)
    by.data[at] = (by.data[at]! * pixels.data[at]!) / 255;
  one.putImageData(by, 0, 0);
  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "copy";
  ctx.drawImage(canvas, 0, 0);
  ctx.restore();
}

/// Paints a fill, stroke or text command. `scale` is the pixels of a unit: a shadow does not
/// follow the transform.
export function drawingPainted(
  ctx: CanvasRenderingContext2D,
  c: Json,
  tools: DrawingTools,
  scale: number,
): void {
  const { source, opacity, blend, shadow, antialias } = c.paint;
  ctx.globalAlpha = opacity;
  drawingBlended(ctx, blend, (onto) => {
    onto.shadowColor = shadow?.color ?? "transparent";
    // The HTML Standard: the blur's standard deviation is half of `shadowBlur`.
    onto.shadowBlur = shadow ? shadow.blur * 2 * scale : 0;
    onto.shadowOffsetX = (shadow?.offsetX ?? 0) * scale;
    onto.shadowOffsetY = (shadow?.offsetY ?? 0) * scale;
    if (antialias !== false) {
      const style = drawingStyle(onto, source, tools);
      if (c.stroke) onto.strokeStyle = style;
      else onto.fillStyle = style;
      drawingShape(onto, c, tools);
      return;
    }
    const shape = drawingHardShape(onto, c, tools);
    onto.save();
    onto.setTransform(1, 0, 0, 1, 0, 0);
    onto.drawImage(shape, 0, 0);
    onto.restore();
  });
}

/// Paints the picture of an `image` or `content` command.
export function drawingImage(ctx: CanvasRenderingContext2D, c: Json, from: DrawingPicture): void {
  const place = c.op === "image" ? c : { x: 0, y: 0 };
  const [x, y, width, height] = drawingPictureRect(place, from) as [0, 0, 0, 0];
  ctx.globalAlpha = c.opacity ?? 1;
  ctx.shadowColor = "transparent";
  // The source rectangle is in the bitmap's own pixels.
  const pixels = (from.image as HTMLCanvasElement).width / from.width || 1;
  const [sx, sy, sw, sh] = ((c.sourceRect as number[]) ?? [0, 0, from.width, from.height]).map(
    (side) => side * pixels,
  ) as [number, number, number, number];
  drawingBlended(ctx, c.blend ?? "source-over", (onto) => {
    drawingSmoothing(onto, c.interpolation);
    if (c.sourceRect) onto.drawImage(from.image, sx, sy, sw, sh, x, y, width, height);
    else onto.drawImage(from.image, x, y, width, height);
  });
}
