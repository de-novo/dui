// Also embedded as a standalone function in render-page's classic script.
// Draws a model `drawing` (docs/en/source-model.md, Drawings) with the browser's own Canvas
// 2D context, so the browser's picture of the model is what the comparison measures
// against. `unsupported` commands draw nothing; renderers report them.
export function paintDrawing(
  doc: Document,
  drawing: unknown,
): HTMLCanvasElement | undefined {
  type Json = Record<string, any>;
  const finite = (value: unknown): value is number =>
    typeof value === "number" && Number.isFinite(value);
  function path(data: Json): Path2D {
    const out = new Path2D();
    for (const s of data?.segments ?? []) {
      if (s.kind === "move") out.moveTo(s.x, s.y);
      else if (s.kind === "line") out.lineTo(s.x, s.y);
      else if (s.kind === "quad") out.quadraticCurveTo(s.x1, s.y1, s.x, s.y);
      else if (s.kind === "cubic")
        out.bezierCurveTo(s.x1, s.y1, s.x2, s.y2, s.x, s.y);
      else if (s.kind === "arc")
        out.ellipse(
          s.cx,
          s.cy,
          s.rx,
          s.ry,
          s.rotation,
          s.start,
          s.end,
          s.counterclockwise,
        );
      else if (s.kind === "close") out.closePath();
    }
    return out;
  }
  function source(
    ctx: CanvasRenderingContext2D,
    data: Json,
  ): string | CanvasGradient {
    if (data.kind === "color") return data.color;
    let gradient: CanvasGradient;
    if (data.kind === "linearGradient")
      gradient = ctx.createLinearGradient(data.x0, data.y0, data.x1, data.y1);
    else if (data.kind === "radialGradient")
      gradient = ctx.createRadialGradient(
        data.x0,
        data.y0,
        data.r0,
        data.x1,
        data.y1,
        data.r1,
      );
    else gradient = ctx.createConicGradient(data.angle, data.x, data.y);
    for (const stop of data.stops ?? [])
      gradient.addColorStop(stop.offset, stop.color);
    return gradient;
  }
  function paint(ctx: CanvasRenderingContext2D, data: Json, stroke: boolean) {
    const style = source(ctx, data.source);
    if (stroke) ctx.strokeStyle = style;
    else ctx.fillStyle = style;
    ctx.globalAlpha = data.opacity;
    ctx.globalCompositeOperation = data.blend as GlobalCompositeOperation;
    const shadow = data.shadow;
    ctx.shadowColor = shadow?.color ?? "transparent";
    // The HTML Standard: the blur's standard deviation is half of `shadowBlur`.
    ctx.shadowBlur = shadow ? shadow.blur * 2 : 0;
    ctx.shadowOffsetX = shadow?.offsetX ?? 0;
    ctx.shadowOffsetY = shadow?.offsetY ?? 0;
  }
  function line(ctx: CanvasRenderingContext2D, data: Json) {
    ctx.lineWidth = data.width;
    ctx.lineCap = data.cap;
    ctx.lineJoin = data.join;
    ctx.miterLimit = data.miterLimit;
    ctx.setLineDash(data.dash ?? []);
    ctx.lineDashOffset = data.dashOffset ?? 0;
  }
  function text(ctx: CanvasRenderingContext2D, c: Json) {
    const families = (c.font.families as string[])
      .map((name) =>
        /^(serif|sans-serif|monospace|cursive|fantasy|system-ui|math)$/.test(
          name,
        )
          ? name
          : JSON.stringify(name),
      )
      .join(", ");
    ctx.font = `${c.font.italic ? "italic " : ""}${c.font.weight} ${c.font.size}px ${families}`;
    ctx.textAlign = c.align;
    ctx.textBaseline = c.baseline;
    ctx.direction = c.rightToLeft ? "rtl" : "ltr";
    paint(ctx, c.paint, !!c.stroke);
    if (c.stroke) line(ctx, c.stroke);
    const draw = c.stroke ? ctx.strokeText.bind(ctx) : ctx.fillText.bind(ctx);
    if (finite(c.maxWidth)) draw(c.text, c.x, c.y, c.maxWidth);
    else draw(c.text, c.x, c.y);
  }
  function draw(data: Json, depth: number): HTMLCanvasElement | undefined {
    if (!data || !finite(data.width) || !finite(data.height) || depth > 4)
      return;
    const canvas = doc.createElement("canvas");
    canvas.width = Math.round(data.width);
    canvas.height = Math.round(data.height);
    const layers: [CanvasRenderingContext2D, Json][] = [];
    let ctx = canvas.getContext("2d");
    if (!ctx) return;
    for (const c of data.commands ?? []) {
      if (c.op === "save") ctx.save();
      else if (c.op === "restore") ctx.restore();
      else if (c.op === "transform")
        ctx.transform(
          ...(c.matrix as [number, number, number, number, number, number]),
        );
      else if (c.op === "setTransform")
        ctx.setTransform(
          ...(c.matrix as [number, number, number, number, number, number]),
        );
      else if (c.op === "clip") ctx.clip(path(c.path), c.fillRule);
      else if (c.op === "fill") {
        paint(ctx, c.paint, false);
        ctx.fill(path(c.path), c.fillRule);
      } else if (c.op === "stroke") {
        paint(ctx, c.paint, true);
        line(ctx, c.stroke);
        ctx.stroke(path(c.path));
      } else if (c.op === "clear") ctx.clearRect(c.x, c.y, c.width, c.height);
      else if (c.op === "text") text(ctx, c);
      else if (c.op === "image") {
        const image =
          c.image?.kind === "drawing"
            ? draw(c.image.drawing, depth + 1)
            : undefined;
        if (!image) continue;
        ctx.globalAlpha = c.opacity;
        ctx.globalCompositeOperation = c.blend;
        ctx.shadowColor = "transparent";
        ctx.drawImage(image, c.x, c.y, c.width, c.height);
      } else if (c.op === "beginLayer") {
        // A layer is drawn on its own bitmap with the same transform and composited on
        // `endLayer` under the clip of the moment.
        const layer = doc.createElement("canvas");
        layer.width = canvas.width;
        layer.height = canvas.height;
        const inner = layer.getContext("2d");
        if (!inner) return;
        inner.setTransform(ctx.getTransform());
        layers.push([ctx, c]);
        ctx = inner;
      } else if (c.op === "endLayer") {
        const open = layers.pop();
        if (!open) continue;
        const [outer, look] = open;
        const bitmap = ctx.canvas;
        ctx = outer;
        ctx.save();
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.globalAlpha = look.opacity;
        ctx.globalCompositeOperation = look.blend;
        ctx.shadowColor = "transparent";
        ctx.drawImage(bitmap, 0, 0);
        ctx.restore();
      }
    }
    return canvas;
  }
  try {
    return draw(drawing as Json, 0);
  } catch {
    return;
  }
}
