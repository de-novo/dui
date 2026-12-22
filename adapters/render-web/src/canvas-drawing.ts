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
  // A text box is laid out by the browser itself: a hidden block with the box's font,
  // width and `white-space: pre-wrap` gives the lines (from each character's rectangle)
  // and the line height; each line is then drawn at the baseline the browser places in
  // its line box.
  function textBox(ctx: CanvasRenderingContext2D, c: Json) {
    const families = (c.font.families as string[])
      .map((name) =>
        /^(serif|sans-serif|monospace|cursive|fantasy|system-ui|math)$/.test(
          name,
        )
          ? name
          : JSON.stringify(name),
      )
      .join(", ");
    const font = `${c.font.italic ? "italic " : ""}${c.font.weight} ${c.font.size}px ${families}`;
    const block = doc.createElement("div");
    const side = { left: "left", right: "right", center: "center" } as Json;
    block.style.cssText = [
      "position:absolute;left:0;top:0;visibility:hidden;white-space:pre-wrap",
      "overflow-wrap:normal;margin:0;padding:0;border:0",
      `font:${font}`,
      `line-height:${finite(c.lineHeight) ? `${c.lineHeight}px` : "normal"}`,
      `width:${finite(c.width) ? `${c.width}px` : "max-content"}`,
      `direction:${c.rightToLeft ? "rtl" : "ltr"}`,
      `text-align:${side[c.align] ?? c.align}`,
    ].join(";");
    block.textContent = c.text;
    // A zero-size inline block sits on the baseline: its top is the baseline's offset in
    // the first line box, the same in every line of one font.
    const probe = doc.createElement("span");
    probe.style.cssText =
      "display:inline-block;width:0;height:0;vertical-align:baseline";
    doc.body.appendChild(block);
    const origin = block.getBoundingClientRect();
    const node = block.firstChild;
    const range = doc.createRange();
    const lines: { top: number; left: number; start: number; end: number }[] =
      [];
    for (let at = 0; node && at < c.text.length;) {
      const step = (c.text.codePointAt(at) ?? 0) > 0xffff ? 2 : 1;
      range.setStart(node, at);
      range.setEnd(node, at + step);
      const rect = range.getClientRects()[0];
      if (rect && rect.width > 0) {
        const last = lines[lines.length - 1];
        const top = rect.top - origin.top;
        if (!last || Math.abs(top - last.top) > 0.5)
          lines.push({
            top,
            left: rect.left - origin.left,
            start: at,
            end: at + step,
          });
        else {
          last.end = at + step;
          last.left = Math.min(last.left, rect.left - origin.left);
        }
      }
      at += step;
    }
    const height = block.getBoundingClientRect().height;
    const width = origin.width;
    block.textContent = "";
    block.style.width = "max-content";
    block.append(c.text.slice(0, 1) || " ", probe);
    const baselineOffset =
      probe.getBoundingClientRect().top - block.getBoundingClientRect().top;
    block.remove();
    const lineHeight = finite(c.lineHeight)
      ? c.lineHeight
      : height / Math.max(1, lines.length);
    const shown = finite(c.maxLines) ? lines.slice(0, c.maxLines) : lines;
    const boxWidth = finite(c.width) ? c.width : width;
    const boxHeight = finite(c.height) ? c.height : lineHeight * shown.length;
    const left = c.x - c.anchor[0] * boxWidth;
    const top = c.y - c.anchor[1] * boxHeight;
    ctx.save();
    if (finite(c.height)) {
      ctx.beginPath();
      ctx.rect(left, top, boxWidth, c.height);
      ctx.clip();
    }
    ctx.font = font;
    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
    ctx.direction = c.rightToLeft ? "rtl" : "ltr";
    paint(ctx, c.paint, false);
    for (const [index, line] of shown.entries()) {
      const text = c.text.slice(line.start, line.end).replace(/[ \t]+$/, "");
      const baseline = top + index * lineHeight + baselineOffset;
      ctx.fillText(text, left + line.left, baseline);
    }
    ctx.restore();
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
      else if (c.op === "textBox") textBox(ctx, c);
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
