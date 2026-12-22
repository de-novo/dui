// Also embedded as a standalone function in render-page's classic script.
// Draws a model `drawing` (docs/en/source-model.md, Drawings) with the browser's own Canvas
// 2D context, so the browser's picture of the model is what the comparison measures
// against. `unsupported` commands draw nothing; renderers report them.
export function paintDrawing(doc: Document, drawing: unknown): HTMLCanvasElement | undefined {
  type Json = Record<string, any>;
  const finite = (value: unknown): value is number =>
    typeof value === "number" && Number.isFinite(value);
  function path(data: Json): Path2D {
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
  function source(ctx: CanvasRenderingContext2D, data: Json): string | CanvasGradient {
    if (data.kind === "color") return data.color;
    if (data.spread && data.spread !== "pad") return spreadGradient(ctx, data);
    let gradient: CanvasGradient;
    if (data.kind === "linearGradient")
      gradient = ctx.createLinearGradient(data.x0, data.y0, data.x1, data.y1);
    else if (data.kind === "radialGradient")
      gradient = ctx.createRadialGradient(data.x0, data.y0, data.r0, data.x1, data.y1, data.r1);
    else gradient = ctx.createConicGradient(data.angle, data.x, data.y);
    for (const stop of data.stops ?? []) gradient.addColorStop(stop.offset, stop.color);
    return gradient;
  }
  /// A gradient that repeats or reflects its stops past its ends, which Canvas 2D cannot
  /// say, as a padded gradient whose line runs over every whole period the bitmap reaches,
  /// each period written out with its end colors, backwards in every other period when it
  /// reflects. A radial gradient is drawn so only from a point (`r0` 0).
  function spreadGradient(ctx: CanvasRenderingContext2D, data: Json): CanvasGradient {
    const inverse = ctx.getTransform().inverse();
    const { width, height } = ctx.canvas;
    const corners = [
      [0, 0],
      [width, 0],
      [0, height],
      [width, height],
    ].map(([x, y]) => inverse.transformPoint({ x, y }));
    const [dx, dy] = [data.x1 - data.x0, data.y1 - data.y0];
    let [from, to] = [0, 1];
    if (data.kind === "linearGradient") {
      const along = corners.map(
        (p) => ((p.x - data.x0) * dx + (p.y - data.y0) * dy) / (dx * dx + dy * dy),
      );
      [from, to] = [Math.floor(Math.min(...along)), Math.ceil(Math.max(...along))];
    } else {
      if (data.r0 !== 0) throw new Error("a repeated radial gradient needs a start radius of 0");
      // On the cone from a point, a point at distance d from it lies at most at
      // d / (r1 - |focal offset|).
      const reach = data.r1 - Math.hypot(dx, dy);
      if (reach <= 0) throw new Error("the start point is not inside the end circle");
      to = Math.ceil(
        Math.max(...corners.map((p) => Math.hypot(p.x - data.x0, p.y - data.y0))) / reach,
      );
    }
    to = Math.max(to, from + 1);
    if (to - from > 4096) throw new Error("too many periods");
    const span = to - from;
    const gradient =
      data.kind === "linearGradient"
        ? ctx.createLinearGradient(
            data.x0 + from * dx,
            data.y0 + from * dy,
            data.x0 + to * dx,
            data.y0 + to * dy,
          )
        : ctx.createRadialGradient(
            data.x0,
            data.y0,
            0,
            data.x0 + to * dx,
            data.y0 + to * dy,
            to * data.r1,
          );
    const stops = data.stops as Json[];
    const once: Json[] = [
      { offset: 0, color: stops[0].color },
      ...stops,
      { offset: 1, color: stops[stops.length - 1].color },
    ];
    for (let period = from; period < to; period += 1) {
      const backwards = data.spread === "reflect" && Math.abs(period % 2) === 1;
      const run = backwards
        ? once.map((stop): Json => ({ ...stop, offset: 1 - stop.offset })).reverse()
        : once;
      for (const stop of run)
        gradient.addColorStop((period - from + stop.offset) / span, stop.color);
    }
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
        /^(serif|sans-serif|monospace|cursive|fantasy|system-ui|math)$/.test(name)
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
        /^(serif|sans-serif|monospace|cursive|fantasy|system-ui|math)$/.test(name)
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
    probe.style.cssText = "display:inline-block;width:0;height:0;vertical-align:baseline";
    doc.body.appendChild(block);
    const origin = block.getBoundingClientRect();
    const node = block.firstChild;
    const range = doc.createRange();
    const lines: { top: number; left: number; start: number; end: number }[] = [];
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
    const baselineOffset = probe.getBoundingClientRect().top - block.getBoundingClientRect().top;
    block.remove();
    const lineHeight = finite(c.lineHeight) ? c.lineHeight : height / Math.max(1, lines.length);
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
  /// The canvas `filter` of a layer: an SVG filter in the document with the layer's filters
  /// in order, over the whole bitmap, in sRGB, as the HTML Standard lets a canvas filter
  /// name one. A bitmap pixel is one drawing unit, so lengths stay as they are.
  function layerFilter(filters: Json[] | undefined, bitmap: HTMLCanvasElement): string {
    if (!filters?.length) return "none";
    const ns = "http://www.w3.org/2000/svg";
    const svg = doc.createElementNS(ns, "svg");
    svg.setAttribute("width", "0");
    svg.setAttribute("height", "0");
    svg.setAttribute("style", "position:absolute");
    const filter = doc.createElementNS(ns, "filter");
    const id = `dui-layer-filter-${doc.querySelectorAll("filter").length + 1}`;
    const attributes: Record<string, string> = {
      id,
      filterUnits: "userSpaceOnUse",
      primitiveUnits: "userSpaceOnUse",
      x: "0",
      y: "0",
      width: String(bitmap.width),
      height: String(bitmap.height),
      "color-interpolation-filters": "sRGB",
    };
    for (const [name, value] of Object.entries(attributes)) filter.setAttribute(name, value);
    for (const f of filters) {
      const [tag, values]: [string, Record<string, string>] =
        f.kind === "blur"
          ? ["feGaussianBlur", { stdDeviation: `${f.stdDeviationX} ${f.stdDeviationY}` }]
          : f.kind === "offset"
            ? ["feOffset", { dx: String(f.dx), dy: String(f.dy) }]
            : ["feColorMatrix", { type: "matrix", values: f.values.join(" ") }];
      const primitive = doc.createElementNS(ns, tag);
      for (const [name, value] of Object.entries(values)) primitive.setAttribute(name, value);
      filter.appendChild(primitive);
    }
    svg.appendChild(filter);
    doc.body.appendChild(svg);
    return `url(#${id})`;
  }
  function draw(data: Json, depth: number): HTMLCanvasElement | undefined {
    if (!data || !finite(data.width) || !finite(data.height) || depth > 4) return;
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
        ctx.transform(...(c.matrix as [number, number, number, number, number, number]));
      else if (c.op === "setTransform")
        ctx.setTransform(...(c.matrix as [number, number, number, number, number, number]));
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
        const image = c.image?.kind === "drawing" ? draw(c.image.drawing, depth + 1) : undefined;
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
        ctx.filter = layerFilter(look.filters, bitmap);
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
