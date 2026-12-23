// Also embedded as a standalone function in render-page's classic script.
import {
  beginDrawingLayer,
  endDrawingLayer,
  type DrawingContext,
  type DrawingLayer,
} from "./drawing-layers.js";
import { drawingImage, drawingPainted, drawingPath, type DrawingTools } from "./drawing-paint.js";
import { drawingPictureKey, drawnScale, type DrawingPicture } from "./drawing-picture.js";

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
    const context: DrawingContext = (width, height, canvas = doc.createElement("canvas")) => {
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
    const layers: DrawingLayer[] = [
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
      else if (c.op === "beginLayer") beginDrawingLayer(layers, context, data, c);
      else if (c.op === "endLayer") {
        if (layers.length > 1) endDrawingLayer(doc, layers, context);
      } else if (c.op === "image" || c.op === "content") {
        const m = ctx.getTransform();
        const scale = Math.max(Math.hypot(m.a, m.b), Math.hypot(m.c, m.d));
        const image = c.op === "image" ? c.image : { kind: "content" };
        const from = picture(image, c.op === "image" ? drawnScale(c, image, scale) : scale);
        if (from) drawingImage(ctx, c, from);
      }
    }
    while (layers.length > 1) endDrawingLayer(doc, layers, context);
    const drawn = layers[0]!.ctx.canvas;
    if (!linear || depth) return drawn;
    // Chrome shows the numbers of a canvas in linear light as if they were sRGB; drawing it
    // on an sRGB canvas converts them.
    const shown = onto ?? doc.createElement("canvas");
    [shown.width, shown.height] = size;
    shown.getContext("2d")?.drawImage(drawn, 0, 0);
    return shown;
  }
  try {
    return draw(drawing as Json, 0, 1, onto);
  } catch (error) {
    console.warn("drawing", error);
    return;
  }
}
