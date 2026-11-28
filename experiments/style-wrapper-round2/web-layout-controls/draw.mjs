// Draw a lowered plan. Box size and paint come from the geometry sidecar.
// z-index, overflow, gap and flex-direction are emitted only from neutral fields.

function esc(value) {
  return String(value).replace(/[&<>"]/g, (ch) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[ch]));
}
function hex(value) {
  return typeof value === "string" && /^#[0-9a-f]{6}$/.test(value) ? value : null;
}
function lengthText(value) {
  if (typeof value === "number" && Number.isFinite(value)) return `${value}px`;
  if (value && value.unit === "percent" && typeof value.value === "number") return `${value.value}%`;
  return null;
}
function boxStyle(box, extra = []) {
  const parts = [];
  const width = lengthText(box?.width);
  const height = lengthText(box?.height);
  if (width) parts.push(`width:${width}`);
  if (height) parts.push(`height:${height}`);
  if (hex(box?.background)) parts.push(`background:${box.background}`);
  if (box?.position === "relative" || box?.position === "absolute") parts.push(`position:${box.position}`);
  if (typeof box?.left === "number") parts.push(`left:${box.left}px`);
  if (typeof box?.top === "number") parts.push(`top:${box.top}px`);
  parts.push(...extra);
  return parts.join(";");
}

function page(operation, body, sample) {
  const sampleAttr = sample ? ` data-sample="${sample.x},${sample.y}" data-expect="${esc(sample.color)}"` : "";
  return `<!doctype html>
<meta charset="utf-8">
<style>
  * { box-sizing: border-box }
  html, body { margin: 0; background: #fff }
  body { font: 16px system-ui, sans-serif }
</style>
<div data-draw="${esc(operation)}"${sampleAttr}>
${body}
</div>
`;
}

function blockPage(facts) {
  const bodies = facts.map((fact) => {
    const spacing = typeof fact.fields.spacing === "number" ? fact.fields.spacing : null;
    const children = (fact.geometry?.children || []).map((child, index) => {
      const extra = spacing != null && index > 0 ? [`margin-top:${spacing}px`] : [];
      return `<div data-role="child" data-box="${esc(child.id)}" style="${boxStyle(child, extra)}"></div>`;
    });
    return `<div data-role="flow">${children.join("")}</div>`;
  });
  return page("block-format", bodies.join("\n"), null);
}

function inlinePage(facts) {
  const bodies = facts.map((fact) => {
    const direction = fact.fields.direction === "ltr" || fact.fields.direction === "rtl" ? `direction:${fact.fields.direction}` : null;
    const runs = (fact.fields.runs || []).map((run) => {
      if (run.kind === "mark") {
        const style = boxStyle(run, ["display:inline-block"]);
        return `<span data-role="mark" data-box="${esc(run.id)}" style="${style}"></span>`;
      }
      return `<span data-role="text" data-box="${esc(run.id)}">${esc(run.text || "")}</span>`;
    });
    const width = lengthText(fact.geometry?.width);
    const style = [width ? `width:${width}` : null, direction].filter(Boolean).join(";");
    return `<div data-role="line" style="${style}">${runs.join("")}</div>`;
  });
  return page("inline-layout", bodies.join("\n"), null);
}

function flexPage(facts) {
  const bodies = facts.map((fact) => {
    const axis = fact.fields.axis === "vertical" ? "column" : fact.fields.axis === "horizontal" ? "row" : null;
    const extra = ["display:flex"];
    if (axis) extra.push(`flex-direction:${axis}`);
    if (typeof fact.fields.spacing === "number") extra.push(`gap:${fact.fields.spacing}px`);
    const width = lengthText(fact.geometry?.width);
    if (width) extra.push(`width:${width}`);
    const children = (fact.geometry?.children || []).map((child, index) => {
      const role = child.text ? "label" : "icon";
      return `<div data-role="${role}" data-index="${index}" data-box="${esc(child.id)}" style="${boxStyle(child)}">${esc(child.text || "")}</div>`;
    });
    return `<div data-role="axis" style="${extra.join(";")}">${children.join("")}</div>`;
  });
  return page("flex-layout", bodies.join("\n"), null);
}

function scrollPage(facts) {
  const bodies = facts.map((fact) => {
    const axis = fact.fields.axis;
    const extra = [];
    if (axis === "horizontal") extra.push("overflow-x:hidden", "overflow-y:visible");
    else if (axis === "vertical") extra.push("overflow-y:hidden", "overflow-x:visible");
    else extra.push("overflow:visible");
    const child = fact.geometry?.children?.[0];
    const inner = child ? `<div data-role="content" data-box="${esc(child.id)}" style="${boxStyle(child)}"></div>` : "";
    return `<div data-role="port" data-axis="${esc(axis || "unresolved")}" data-box="${esc(fact.geometry?.id || "")}" style="${boxStyle(fact.geometry, extra)}">${inner}</div>`;
  });
  return page("scrollport", bodies.join("\n"), null);
}

function place(box, origin, parentId, acc, parentOf) {
  const positioned = box.position === "absolute" || box.position === "relative";
  const x = (positioned ? origin.x : origin.x) + (positioned ? box.left || 0 : 0);
  const y = (positioned ? origin.y : origin.y) + (positioned ? box.top || 0 : 0);
  const width = typeof box.width === "number" ? box.width : 0;
  const height = typeof box.height === "number" ? box.height : 0;
  acc.push({ id: box.id, x, y, w: width, h: height, background: hex(box.background) });
  if (parentId) parentOf.set(box.id, parentId);
  const next = positioned ? { x, y } : origin;
  for (const child of box.children || []) place(child, next, box.id, acc, parentOf);
}

export function paintSample(geometry, depth) {
  if (!geometry) return null;
  const placed = [];
  const parentOf = new Map();
  place(geometry, { x: 0, y: 0 }, null, placed, parentOf);
  const ink = placed.filter((box) => box.background && box.w > 0 && box.h > 0);
  for (let i = 0; i < ink.length; i += 1) {
    for (let j = i + 1; j < ink.length; j += 1) {
      const a = ink[i];
      const b = ink[j];
      const x0 = Math.max(a.x, b.x);
      const y0 = Math.max(a.y, b.y);
      const x1 = Math.min(a.x + a.w, b.x + b.w);
      const y1 = Math.min(a.y + a.h, b.y + b.h);
      if (x1 - x0 < 2 || y1 - y0 < 2) continue;
      const lca = (() => {
        const chain = new Set();
        let cur = a.id;
        while (cur) { chain.add(cur); cur = parentOf.get(cur); }
        cur = b.id;
        while (cur && !chain.has(cur)) cur = parentOf.get(cur);
        return cur || null;
      })();
      const branch = (id) => {
        let cur = id;
        while (parentOf.get(cur) && parentOf.get(cur) !== lca) cur = parentOf.get(cur);
        return cur;
      };
      const branchA = branch(a.id);
      const branchB = branch(b.id);
      const zA = Number.isInteger(depth?.[branchA]) ? depth[branchA] : null;
      const zB = Number.isInteger(depth?.[branchB]) ? depth[branchB] : null;
      let winner = b;
      if (zA != null && zB != null && zA !== zB) winner = zA > zB ? a : b;
      else if (zA != null && zB == null) winner = a;
      else if (zB != null && zA == null) winner = b;
      return { x: Math.floor((x0 + x1) / 2), y: Math.floor((y0 + y1) / 2), color: winner.background, branches: { [branchA]: zA, [branchB]: zB } };
    }
  }
  return null;
}

function paintNode(box, depth) {
  const z = Number.isInteger(depth?.[box.id]) ? depth[box.id] : null;
  const extra = z == null ? [] : [`z-index:${z}`];
  const children = (box.children || []).map((child) => paintNode(child, depth)).join("");
  return `<div data-role="layer" data-box="${esc(box.id)}" style="${boxStyle(box, extra)}">${esc(box.text || "")}${children}</div>`;
}

function paintPage(facts) {
  const fact = facts[0];
  const sample = paintSample(fact?.geometry, fact?.fields?.depth || {});
  const body = fact?.geometry ? paintNode(fact.geometry, fact.fields.depth || {}) : "";
  return page("paint-stacking-context", body, sample);
}

export function drawFacts(meaning, facts) {
  if (!facts.length) return page("unsupported", "<!-- no neutral fact -->", null);
  const operation = facts[0].draw;
  if (facts.some((fact) => fact.draw !== operation)) throw Error("mixed draw operations for " + meaning);
  if (meaning === "flow.block" && operation === "block-format") return blockPage(facts);
  if (meaning === "flow.inline" && operation === "inline-layout") return inlinePage(facts);
  if (meaning === "layout.axis" && operation === "flex-layout") return flexPage(facts);
  if (meaning === "scroll.axis" && operation === "scrollport") return scrollPage(facts);
  if (meaning === "paint.order" && operation === "paint-stacking-context") return paintPage(facts);
  throw Error("unexpected draw " + meaning + " " + operation);
}
