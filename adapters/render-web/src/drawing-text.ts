// Also embedded as standalone functions in render-page's classic script.
type Json = Record<string, any>;

/// The CSS `font` of a model drawing's text.
export function drawingFont(font: Json): string {
  const families = (font.families as string[])
    .map((name) =>
      /^(serif|sans-serif|monospace|cursive|fantasy|system-ui|math)$/.test(name)
        ? name
        : JSON.stringify(name),
    )
    .join(", ");
  return `${font.italic ? "italic " : ""}${font.weight} ${font.size}px ${families}`;
}

/// A line of text of a model drawing. The paint and the pen are already set.
export function drawingLine(ctx: CanvasRenderingContext2D, c: Json): void {
  ctx.font = drawingFont(c.font);
  ctx.textAlign = c.align;
  ctx.textBaseline = c.baseline;
  ctx.direction = c.rightToLeft ? "rtl" : "ltr";
  ctx.textRendering = c.exactPositions ? "geometricPrecision" : "auto";
  const draw = c.stroke ? ctx.strokeText.bind(ctx) : ctx.fillText.bind(ctx);
  if (Number.isFinite(c.maxWidth)) draw(c.text, c.x, c.y, c.maxWidth);
  else draw(c.text, c.x, c.y);
}

/// The lines of a text box as the browser lays them out: a hidden block with the box's font,
/// width and `white-space: pre-wrap` gives each character's rectangle and the line height,
/// and a probe the baseline inside a line box.
export function drawingLines(doc: Document, c: Json): Json {
  const given = (value: unknown): value is number => Number.isFinite(value);
  const block = doc.createElement("div");
  block.style.cssText = [
    "position:absolute;left:0;top:0;visibility:hidden;white-space:pre-wrap",
    "overflow-wrap:normal;margin:0;padding:0;border:0",
    `font:${drawingFont(c.font)}`,
    `line-height:${given(c.lineHeight) ? `${c.lineHeight}px` : "normal"}`,
    `width:${given(c.width) ? `${c.width}px` : "max-content"}`,
    `direction:${c.rightToLeft ? "rtl" : "ltr"}`,
    `text-align:${c.align}`,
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
  const [first, end] = c.range ?? [0, c.text.length];
  const lines: { top: number; left: number; start: number; end: number }[] = [];
  let tops = -1;
  let count = 0;
  for (let at = 0; node && at < c.text.length;) {
    const step = (c.text.codePointAt(at) ?? 0) > 0xffff ? 2 : 1;
    range.setStart(node, at);
    range.setEnd(node, at + step);
    const rect = range.getClientRects()[0];
    if (rect && rect.width > 0) {
      const [top, left] = [rect.top - origin.top, rect.left - origin.left];
      if (count === 0 || Math.abs(top - tops) > 0.5) {
        tops = top;
        count += 1;
      }
      if (at >= first && at < end) {
        const line = lines[count - 1];
        if (line) {
          line.end = at + step;
          line.left = Math.min(line.left, left);
        } else lines[count - 1] = { top, left, start: at, end: at + step };
      }
    }
    at += step;
  }
  const { height, width } = origin;
  block.textContent = "";
  block.style.width = "max-content";
  block.append(c.text.slice(0, 1) || " ", probe);
  const baseline = probe.getBoundingClientRect().top - block.getBoundingClientRect().top;
  block.remove();
  const lineHeight = given(c.lineHeight) ? c.lineHeight : height / Math.max(1, count);
  return { lines, count, lineHeight, baseline, width };
}

/// A paragraph of a model drawing. The paint and the pen are already set.
export function drawingTextBox(doc: Document, ctx: CanvasRenderingContext2D, c: Json): void {
  const laid = drawingLines(doc, c);
  const given = (value: unknown): value is number => Number.isFinite(value);
  const most = given(c.maxLines) ? c.maxLines : laid.count;
  const width = given(c.width) ? c.width : laid.width;
  const height = given(c.height) ? c.height : laid.lineHeight * Math.min(most, laid.count);
  const left = c.x - c.anchor[0] * width;
  const top = c.y - c.anchor[1] * height;
  ctx.save();
  if (given(c.height)) {
    ctx.beginPath();
    ctx.rect(left, top, width, c.height);
    ctx.clip();
  }
  ctx.font = drawingFont(c.font);
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.direction = c.rightToLeft ? "rtl" : "ltr";
  const draw = c.stroke ? ctx.strokeText.bind(ctx) : ctx.fillText.bind(ctx);
  // A line without a character in the range has no entry.
  (laid.lines as Json[]).forEach((line, index) => {
    if (index >= most) return;
    const text = c.text.slice(line.start, line.end).replace(/[ \t]+$/, "");
    draw(text, left + line.left, top + index * laid.lineHeight + laid.baseline);
  });
  ctx.restore();
}
