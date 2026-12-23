// The bitmaps a drawing's commands paint on, one for each open layer.
// Also embedded as standalone functions in render-page's classic script.
import { drawingContinued, drawingFilter } from "./drawing-filter.js";
import { drawingBlended } from "./drawing-paint.js";
import { projectLayer, projectionArea } from "./drawing-projection.js";

type Json = Record<string, any>;

export type DrawingContext = (
  width: number,
  height: number,
  canvas?: HTMLCanvasElement,
) => CanvasRenderingContext2D;

export type DrawingLayer = {
  ctx: CanvasRenderingContext2D;
  look?: Json;
  /// Drawing units to pixels, before any transform of the commands.
  base: DOMMatrix;
  density: number;
  /// The part of the drawing the bitmap shows, in drawing units.
  area: number[];
};

/// The bitmap of a layer with its filters, of `scale` pixels a unit.
export function drawingFiltered(
  doc: Document,
  context: DrawingContext,
  bitmap: HTMLCanvasElement,
  look: Json,
  scale: number,
): HTMLCanvasElement {
  const filtered = context(bitmap.width, bitmap.height);
  // A blur that goes on past the edges reads them from a larger bitmap.
  const blur = (look.filters as Json[]).find((f) => (f.past ?? "decal") !== "decal");
  const margin = blur ? Math.ceil(6 * Math.max(blur.stdDeviationX, blur.stdDeviationY) * scale) : 0;
  const source = blur ? drawingContinued(doc, bitmap, margin, blur.past) : bitmap;
  filtered.filter = drawingFilter(doc, look, source, scale, margin);
  filtered.drawImage(source, -margin, -margin);
  return filtered.canvas;
}

/// Opens a layer over the last of `layers`, for the drawing `data`.
export function beginDrawingLayer(
  layers: DrawingLayer[],
  context: DrawingContext,
  data: Json,
  look: Json,
): void {
  const outer = layers[layers.length - 1]!;
  const { canvas } = outer.ctx;
  let next: DrawingLayer;
  if (look.projection) {
    const shown = projectionArea(look.projection, data.width, data.height);
    const [left, up, width, height] = shown.area as [number, number, number, number];
    next = {
      ctx: context(Math.round(width * shown.density), Math.round(height * shown.density)),
      base: new DOMMatrix().scale(shown.density).translate(-left, -up),
      ...shown,
    };
  } else next = { ...outer, ctx: context(canvas.width, canvas.height) };
  // The transform of the moment stays, over the pixels of the new bitmap.
  const moved = outer.base.inverse().multiply(outer.ctx.getTransform());
  next.ctx.setTransform(next.base.multiply(moved));
  layers.push({ ...next, look });
}

/// Closes the last of `layers` and paints it on the one below, as its look says.
export function endDrawingLayer(
  doc: Document,
  layers: DrawingLayer[],
  context: DrawingContext,
): void {
  const { ctx: inner, look, density: from, area } = layers.pop()!;
  const { ctx, density: to } = layers[layers.length - 1]!;
  let bitmap = inner.canvas;
  if (look!.filters?.length) bitmap = drawingFiltered(doc, context, bitmap, look!, from);
  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = look!.opacity;
  ctx.shadowColor = "transparent";
  if (look!.projection) {
    // The matrix maps units; the pixels of the outer bitmap are `to` of them each.
    const matrix = (look!.projection as number[]).map((value, at) => (at < 6 ? value * to : value));
    bitmap = projectLayer(bitmap, { area, density: from }, matrix, ctx.canvas);
  }
  drawingBlended(ctx, look!.blend, (onto) => onto.drawImage(bitmap, 0, 0));
  ctx.restore();
}
