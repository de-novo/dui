// Also embedded as a standalone function in render-page's classic script.
import { drawingFilter } from "./drawing-filter.js";
import { drawingPainted, drawingPath, type DrawingTools } from "./drawing-paint.js";
import {
  drawingPictureKey,
  drawingPictureRect,
  drawingSmoothing,
  type DrawingPicture,
} from "./drawing-picture.js";
import { projectLayer, projectionArea } from "./drawing-projection.js";

type Json = Record<string, any>;

/// Draws a model `drawing` (docs/en/source-model.md, Drawings) with the browser's own Canvas
/// 2D context, so the browser's picture of the model is what the comparison measures
/// against. `unsupported` commands draw nothing; renderers report them. A picture that is not
/// among `pictures` draws nothing. `onto` is painted again when given.
export function paintDrawing(
  doc: Document,
  drawing: unknown,
  pictures?: Map<string, DrawingPicture>,
  onto?: HTMLCanvasElement,
): HTMLCanvasElement | undefined {
  type Layer = {
    ctx: CanvasRenderingContext2D;
    look?: Json;
    /// Drawing units to pixels, before any transform of the commands.
    base: DOMMatrix;
    density: number;
    area: number[];
  };
  const finite = (value: unknown): value is number =>
    typeof value === "number" && Number.isFinite(value);
  function draw(
    data: Json,
    depth: number,
    density: number,
    target?: HTMLCanvasElement,
  ): HTMLCanvasElement | undefined {
    if (!data || !finite(data.width) || !finite(data.height) || depth > 4) return;
    const linear = data.colorSpace === "srgb-linear";
    const context = (width: number, height: number, canvas = doc.createElement("canvas")) => {
      canvas.width = width;
      canvas.height = height;
      // Linear light needs more than 8 bits for the dark colors.
      const settings = linear ? { colorSpace: "srgb-linear", colorType: "float16" } : {};
      const ctx = canvas.getContext("2d", settings as CanvasRenderingContext2DSettings);
      if (!ctx) throw new Error("no canvas");
      return ctx;
    };
    const size = [data.width, data.height].map((side) =>
      Math.max(1, Math.round(side * density)),
    ) as [number, number];
    const whole = new DOMMatrix([density, 0, 0, density, 0, 0]);
    const area = [0, 0, data.width, data.height];
    const layers: Layer[] = [
      { ctx: context(...size, linear ? undefined : target), base: whole, density, area },
    ];
    const top = () => layers[layers.length - 1]!;
    top().ctx.setTransform(whole);
    const picture = (image: Json, scale: number): DrawingPicture | undefined => {
      if (image.kind !== "drawing") return pictures?.get(drawingPictureKey(image));
      // A canvas drawn into a canvas is its bitmap; other drawings are drawn at any size.
      const nested = image.drawing as Json;
      const sharp = nested.source === "canvas-2d" ? 1 : scale;
      const bitmap = draw(nested, depth + 1, sharp);
      return bitmap && { image: bitmap, width: nested.width, height: nested.height };
    };
    const tools: DrawingTools = {
      doc,
      space: linear ? "srgb-linear" : "srgb",
      picture,
      blank: () => context(top().ctx.canvas.width, top().ctx.canvas.height),
      held() {
        const out = tools.blank();
        for (const layer of layers)
          if (layer.density === top().density) out.drawImage(layer.ctx.canvas, 0, 0);
        return out.canvas;
      },
    };
    const endLayer = () => {
      const { ctx: inner, look, density: from, area: part } = layers.pop()!;
      const { ctx, density: to } = top();
      let bitmap = inner.canvas;
      if (look!.filters?.length) {
        const filtered = context(bitmap.width, bitmap.height);
        filtered.filter = drawingFilter(doc, look!, bitmap, from);
        filtered.drawImage(bitmap, 0, 0);
        bitmap = filtered.canvas;
      }
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = look!.opacity;
      ctx.globalCompositeOperation = look!.blend;
      ctx.shadowColor = "transparent";
      if (look!.projection) {
        // The matrix maps units; the pixels of the outer bitmap are `to` of them each.
        const matrix = (look!.projection as number[]).map((value, at) =>
          at < 6 ? value * to : value,
        );
        bitmap = projectLayer(bitmap, { area: part, density: from }, matrix, ctx.canvas);
      }
      ctx.drawImage(bitmap, 0, 0);
      ctx.restore();
    };
    const beginLayer = (look: Json) => {
      const outer = top();
      const { canvas } = outer.ctx;
      let next: Layer;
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
    };
    for (const c of (data.commands ?? []) as Json[]) {
      const { ctx, base } = top();
      if (c.op === "save") ctx.save();
      else if (c.op === "restore") ctx.restore();
      else if (c.op === "transform") ctx.transform(...(c.matrix as [1, 0, 0, 1, 0, 0]));
      else if (c.op === "setTransform") ctx.setTransform(base.multiply(new DOMMatrix(c.matrix)));
      else if (c.op === "clip") ctx.clip(drawingPath(c.path), c.fillRule);
      else if (c.op === "clear") ctx.clearRect(c.x, c.y, c.width, c.height);
      else if (/^(fill|stroke|text|textBox)$/.test(c.op))
        drawingPainted(ctx, c, tools, top().density);
      else if (c.op === "beginLayer") beginLayer(c);
      else if (c.op === "endLayer") {
        if (layers.length > 1) endLayer();
      } else if (c.op === "image" || c.op === "content") {
        const m = ctx.getTransform();
        const scale = Math.max(Math.hypot(m.a, m.b), Math.hypot(m.c, m.d));
        const image = c.op === "image" ? c.image : { kind: "content" };
        const from = picture(image, c.op === "image" ? drawnScale(c, image, scale) : scale);
        if (!from) continue;
        const place = c.op === "image" ? c : { x: 0, y: 0 };
        const [x, y, width, height] = drawingPictureRect(place, from) as [0, 0, 0, 0];
        ctx.globalAlpha = c.opacity ?? 1;
        ctx.globalCompositeOperation = c.blend ?? "source-over";
        ctx.shadowColor = "transparent";
        drawingSmoothing(ctx, c.interpolation);
        // The source rectangle is in the bitmap's own pixels.
        const pixels = (from.image as HTMLCanvasElement).width / from.width || 1;
        if (c.sourceRect) {
          const [sx, sy, sw, sh] = (c.sourceRect as number[]).map((side) => side * pixels) as [
            number,
            number,
            number,
            number,
          ];
          ctx.drawImage(from.image, sx, sy, sw, sh, x, y, width, height);
        } else ctx.drawImage(from.image, x, y, width, height);
      }
    }
    while (layers.length > 1) endLayer();
    const drawn = layers[0]!.ctx.canvas;
    if (!linear || depth) return drawn;
    // Chrome shows the numbers of a canvas in linear light as if they were sRGB; drawing it
    // on an sRGB canvas converts them.
    const shown = onto ?? doc.createElement("canvas");
    [shown.width, shown.height] = size;
    shown.getContext("2d")?.drawImage(drawn, 0, 0);
    return shown;
  }
  // The pixels a unit of a nested drawing takes when an image command draws it.
  function drawnScale(c: Json, image: Json, scale: number): number {
    if (image.kind !== "drawing") return scale;
    const own = { image: undefined!, width: image.drawing.width, height: image.drawing.height };
    const [, , width, height] = drawingPictureRect(c, own) as [0, 0, 0, 0];
    const [, , w, h] = c.sourceRect ?? [0, 0, own.width, own.height];
    return scale * Math.max(width / w, height / h);
  }
  try {
    return draw(drawing as Json, 0, 1, onto);
  } catch (error) {
    console.warn("drawing", error);
    return;
  }
}
