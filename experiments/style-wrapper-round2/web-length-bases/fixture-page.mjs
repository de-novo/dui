// Build the independent measurement page from its fixed inputs and lowered plan.
import { lengthDeclaration, px } from "./draw.mjs";

function esc(value) {
  return String(value).replace(/[&<>"]/g, (ch) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[ch]));
}

export function draw(plan, context, mode) {
  const resolvedContext = context || plan.context;
  const rules = [];
  rules.push(`html { font-size: ${px(resolvedContext.rootFontPx)}; background: ${plan.page.background} }`);
  rules.push(`body { margin: ${px(plan.page.marginPx)}; background: ${plan.page.background}; font-family: ${plan.page.fontFamily} }`);
  rules.push(`.parent { width: ${px(resolvedContext.parentWidthPx)}; font-size: ${px(resolvedContext.parentFontPx)}; background: ${plan.parent.background} }`);
  const applied = [];
  for (const row of plan.cases) {
    const length = lengthDeclaration(row, resolvedContext, mode);
    applied.push({ id: row.id, property: length.property, value: length.value, diagnostic: length.diagnostic, reference: row.fields.reference });
    if (!length.value) continue;
    const paint = [];
    paint.push(`${length.property}: ${length.value}`);
    if (typeof row.paint.ownFontPx === "number") paint.push(`font-size: ${px(row.paint.ownFontPx)}`);
    if (typeof row.paint.widthPx === "number") paint.push(`width: ${px(row.paint.widthPx)}`);
    if (typeof row.paint.heightPx === "number") paint.push(`height: ${px(row.paint.heightPx)}`);
    if (typeof row.paint.lineHeight === "number") paint.push(`line-height: ${row.paint.lineHeight}`);
    if (row.paint.background) paint.push(`background: ${row.paint.background}`);
    if (row.paint.color) paint.push(`color: ${row.paint.color}`);
    rules.push(`.${row.id} { ${paint.join("; ")} }`);
  }
  const body = plan.cases.map((row) => {
    const text = row.text ? esc(row.text) : "";
    return `<div class="${esc(row.id)}" data-case="${esc(row.id)}">${text}</div>`;
  }).join("\n");
  const html = `<!doctype html>
<meta charset="utf-8">
<title>length bases</title>
<style>
${rules.join("\n")}
</style>
<div class="parent" data-role="parent" data-mode="${esc(mode)}">
${body}
</div>
`;
  return { html, applied };
}

export function drawWithheld(plan, context) {
  const resolvedContext = context || plan.context;
  const html = `<!doctype html>
<meta charset="utf-8">
<title>length bases</title>
<style>
html { font-size: ${px(resolvedContext.rootFontPx)}; background: ${plan.page.background} }
body { margin: ${px(plan.page.marginPx)}; background: ${plan.page.background}; font-family: ${plan.page.fontFamily} }
.parent { width: ${px(resolvedContext.parentWidthPx)}; font-size: ${px(resolvedContext.parentFontPx)}; background: ${plan.parent.background} }
</style>
<div class="parent" data-role="parent" data-mode="withheld"></div>
`;
  return { html, applied: [] };
}
