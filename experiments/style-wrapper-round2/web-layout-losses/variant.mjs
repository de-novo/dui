// Research-only variant. The live registry is read to show that it drops
// these inputs. Nothing here writes the registry, the v1 schema, or the
// previous control experiment. Chrome performs collapse, flex, and clipping.
// Declared model values are copied through. Used pixels and class tokens are not.

import { compile } from "../../platform-style-rules/registry.mjs";
import { drawFacts } from "../web-layout-controls/draw.mjs";

const registry = compile();
const blockEdges = [
  ["marginTop", "block-start", "margin-top"],
  ["marginBottom", "block-end", "margin-bottom"],
];

function stylesOf(node) {
  const map = new Map();
  for (const item of node?.style || []) if (!map.has(item.property)) map.set(item.property, item);
  return map;
}
function keyword(map, property) {
  const item = map.get(property);
  return item?.value?.kind === "keyword" ? item.value.value : null;
}
function provenance(item) {
  if (!item?.from) return null;
  const location = item.from.location || {};
  return {
    text: (item.from.text || "").trim(),
    file: location.file || null,
    line: location.line || null,
    column: location.column || null,
  };
}
function cssOf(item) {
  const value = item?.value;
  if (!value) return null;
  if (value.kind === "length" && value.unit === "px" && typeof value.value === "number") return `${value.value}px`;
  if (value.kind === "length" && value.unit === "percent" && typeof value.value === "number") return `${value.value}%`;
  if (value.kind === "number" && typeof value.value === "number") return String(value.value);
  if (value.kind === "keyword" && typeof value.value === "string") return value.value;
  return null;
}
function edge(map, property, side, cssName) {
  const item = map.get(property);
  const css = cssOf(item);
  if (!item || css == null) return null;
  return { side, property: cssName, sourceProperty: property, css, provenance: provenance(item) };
}
function walk(node, visit) {
  if (!node || node.kind !== "element") return;
  visit(node);
  for (const child of node.children || []) walk(child, visit);
}
function classTokenCount(node) {
  return (node.unresolvedStyle || []).filter((item) => item.syntax === "class").length;
}

function readMargins(root) {
  const boxes = [];
  const adjoining = [];
  let ignoredClassTokens = 0;
  walk(root, (node) => {
    ignoredClassTokens += classTokenCount(node);
    const map = stylesOf(node);
    const blockStart = edge(map, ...blockEdges[0]);
    const blockEnd = edge(map, ...blockEdges[1]);
    if (blockStart || blockEnd) boxes.push({ id: node.id, blockStart, blockEnd });
    const display = keyword(map, "display");
    const context = display === "flex" || display === "grid" ? "flex-or-grid" : "block";
    const kids = (node.children || []).filter((child) => child.kind === "element");
    if (context !== "block" || kids.length < 2) return;
    const parentMap = map;
    for (let index = 0; index < kids.length - 1; index += 1) {
      adjoining.push({
        parentId: node.id,
        formattingContext: "block",
        parentPaddingDeclared: ["paddingTop", "paddingBottom", "paddingLeft", "paddingRight", "padding"].some((property) => parentMap.has(property)),
        parentBorderDeclared: ["borderTopWidth", "borderBottomWidth", "border", "borderWidth"].some((property) => parentMap.has(property)),
        parentGapDeclared: ["gap", "rowGap"].some((property) => parentMap.has(property)),
        before: { id: kids[index].id, edge: "block-end" },
        after: { id: kids[index + 1].id, edge: "block-start" },
      });
    }
  });
  return {
    writingMode: "absent",
    physicalMap: "initial-horizontal-tb",
    ignoredClassTokens,
    boxes,
    adjoining,
  };
}

function readFlex(root) {
  const containers = [];
  walk(root, (node) => {
    const map = stylesOf(node);
    if (keyword(map, "display") !== "flex") return;
    const align = map.get("alignItems");
    const items = [];
    for (const child of node.children || []) {
      if (child.kind !== "element") continue;
      const childMap = stylesOf(child);
      const grow = childMap.get("grow");
      const shrink = childMap.get("shrink");
      const basis = childMap.get("flexBasis");
      items.push({
        id: child.id,
        grow: grow && cssOf(grow) != null ? { css: cssOf(grow), provenance: provenance(grow) } : null,
        shrink: shrink && cssOf(shrink) != null ? { css: cssOf(shrink), provenance: provenance(shrink) } : null,
        basis: basis && cssOf(basis) != null ? { css: cssOf(basis), provenance: provenance(basis) } : null,
      });
    }
    containers.push({
      id: node.id,
      alignItems: align && keyword(map, "alignItems") ? { css: keyword(map, "alignItems"), provenance: provenance(align) } : null,
      items,
    });
  });
  return { containers };
}

function axisFromText(text) {
  if (/^\s*overflow-x\s*:/.test(text)) return ["horizontal"];
  if (/^\s*overflow-y\s*:/.test(text)) return ["vertical"];
  if (/^\s*overflow\s*:/.test(text)) return ["horizontal", "vertical"];
  return [];
}

function readOverflow(root) {
  const ports = [];
  walk(root, (node) => {
    const map = stylesOf(node);
    const found = [];
    for (const property of ["overflowX", "overflowY", "overflow"]) {
      const item = map.get(property);
      const css = item ? keyword(map, property) : null;
      if (!item || !css) continue;
      if (!["auto", "scroll", "hidden", "visible", "clip"].includes(css)) continue;
      found.push({ property, css, item, text: (item.from?.text || "").trim() });
    }
    if (!found.length) return;
    const groups = new Map();
    for (const entry of found) {
      const key = entry.text || entry.property;
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(entry);
    }
    const axes = [];
    for (const entries of groups.values()) {
      const sample = entries[0];
      const appliesTo = axisFromText(sample.text);
      const kind = appliesTo.length === 2 ? "shorthand" : "longhand";
      const shared = {
        kind,
        text: sample.text,
        modelProperties: entries.map((entry) => entry.property),
        appliesTo,
        file: sample.item.from?.location?.file || null,
        line: sample.item.from?.location?.line || null,
        column: sample.item.from?.location?.column || null,
      };
      const targets = appliesTo.length ? appliesTo : [];
      for (const axis of targets) {
        axes.push({ axis, policy: sample.css, provenance: shared });
      }
    }
    if (axes.length) ports.push({ id: node.id, axes });
  });
  return { ports };
}

export function readKept(model) {
  const roots = (model.components || []).map((component) => component.root).filter(Boolean);
  const margins = { writingMode: "absent", physicalMap: "initial-horizontal-tb", ignoredClassTokens: 0, boxes: [], adjoining: [] };
  const flex = { containers: [] };
  const overflow = { ports: [] };
  for (const root of roots) {
    const block = readMargins(root);
    margins.ignoredClassTokens += block.ignoredClassTokens;
    margins.boxes.push(...block.boxes);
    margins.adjoining.push(...block.adjoining);
    flex.containers.push(...readFlex(root).containers);
    overflow.ports.push(...readOverflow(root).ports);
  }
  return { margins, flex, overflow };
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

export function inverseKept(kept, meaning) {
  const copy = clone(kept);
  if (meaning === "flow.block") {
    const pair = copy.margins.adjoining.find((item) => item.formattingContext === "block");
    const box = pair && copy.margins.boxes.find((item) => item.id === pair.before.id);
    if (box?.blockEnd) box.blockEnd = { ...box.blockEnd, css: "0", mutated: "plan" };
    else if (pair) {
      const after = copy.margins.boxes.find((item) => item.id === pair.after.id);
      if (after?.blockStart) after.blockStart = { ...after.blockStart, css: "0", mutated: "plan" };
    }
    return { margins: copy.margins, flex: { containers: [] }, overflow: { ports: [] } };
  }
  if (meaning === "layout.axis") {
    for (const container of copy.flex.containers) {
      if (container.alignItems) container.alignItems = { ...container.alignItems, css: "flex-start", mutated: "plan" };
      for (const item of container.items) {
        if (item.shrink) item.shrink = { ...item.shrink, css: "1", mutated: "plan" };
        if (item.basis) item.basis = { ...item.basis, css: "auto", mutated: "plan" };
      }
    }
    return { margins: { ...copy.margins, boxes: [], adjoining: [] }, flex: copy.flex, overflow: { ports: [] } };
  }
  if (meaning === "scroll.axis") {
    for (const port of copy.overflow.ports) {
      for (const axis of port.axes) axis.policy = "visible", axis.mutated = "plan";
    }
    return copy;
  }
  return { margins: { ...copy.margins, boxes: [], adjoining: [] }, flex: { containers: [] }, overflow: { ports: [] } };
}

export function project(kept, meaning, arm) {
  const emptyMargins = { ...kept.margins, boxes: [], adjoining: [] };
  if (arm === "margins") return { margins: kept.margins, flex: { containers: [] }, overflow: { ports: [] } };
  if (arm === "flex") return { margins: emptyMargins, flex: kept.flex, overflow: { ports: [] } };
  if (arm === "overflow") return { margins: emptyMargins, flex: { containers: [] }, overflow: kept.overflow };
  if (arm === "combined") return kept;
  if (arm === "inverse") return inverseKept(kept, meaning);
  throw Error("unknown arm " + arm);
}

export function registryDrop() {
  const location = { file: "<research>", line: 1, column: 1 };
  const flex = registry.extract({
    platform: "web",
    operation: "display:flex",
    location,
    values: { axis: "horizontal", children: ["item"], spacing: 8, grow: "1", shrink: "0", basis: "24px", alignItems: "center" },
  });
  const block = registry.extract({
    platform: "web",
    operation: "display:block",
    location,
    values: { children: ["a", "b"], blockStart: "16px", blockEnd: "24px" },
  });
  const scroll = registry.extract({
    platform: "web",
    operation: "overflow:auto",
    location,
    values: { axis: "horizontal", content: { width: 160 }, overflowX: "hidden", overflowY: "auto" },
  });
  const keptNames = (result) => Object.keys(result.fields || {}).sort();
  const dropped = (result) => (result.diagnostics || []).filter((item) => item.code === "platform-specific-field").map((item) => item.field).sort();
  return {
    flex: { kept: keptNames(flex), dropped: dropped(flex) },
    block: { kept: keptNames(block), dropped: dropped(block) },
    scroll: { kept: keptNames(scroll), dropped: dropped(scroll) },
  };
}

function appendStyle(html, id, parts) {
  if (!parts.length) return html;
  const needle = `data-box="${id}"`;
  const at = html.indexOf(needle);
  if (at < 0) throw Error("candidate has no box " + id);
  const tagStart = html.lastIndexOf("<", at);
  const tagEnd = html.indexOf(">", at);
  let tag = html.slice(tagStart, tagEnd);
  const addition = parts.join(";");
  if (tag.includes('style="')) tag = tag.replace(/style="([^"]*)"/, (match, style) => `style="${[style, addition].filter(Boolean).join(";")}"`);
  else tag = tag.replace(needle, `${needle} style="${addition}"`);
  return html.slice(0, tagStart) + tag + html.slice(tagEnd);
}

function appendRoleStyle(html, role, parts) {
  if (!parts.length) return html;
  const needle = `data-role="${role}"`;
  const at = html.indexOf(needle);
  if (at < 0) throw Error("candidate has no role " + role);
  const tagStart = html.lastIndexOf("<", at);
  const tagEnd = html.indexOf(">", at);
  let tag = html.slice(tagStart, tagEnd);
  const addition = parts.join(";");
  if (tag.includes('style="')) tag = tag.replace(/style="([^"]*)"/, (match, style) => `style="${[style, addition].filter(Boolean).join(";")}"`);
  else tag = tag.replace(needle, `${needle} style="${addition}"`);
  return html.slice(0, tagStart) + tag + html.slice(tagEnd);
}

function replaceOverflow(html, id, axes) {
  const needle = `data-box="${id}"`;
  const at = html.indexOf(needle);
  if (at < 0) throw Error("candidate has no port " + id);
  const tagStart = html.lastIndexOf("<", at);
  const tagEnd = html.indexOf(">", at);
  let tag = html.slice(tagStart, tagEnd);
  const declared = axes.map((axis) => `${axis.axis === "horizontal" ? "overflow-x" : "overflow-y"}:${axis.policy}`).join(";");
  const kind = axes.some((axis) => axis.provenance?.kind === "shorthand") ? "shorthand" : "longhand";
  const text = axes[0]?.provenance?.text || "";
  tag = tag.replace(/style="([^"]*)"/, (match, style) => {
    const kept = style.split(";").filter((part) => part && !/^overflow(-x|-y)?\s*:/.test(part));
    return `style="${[...kept, declared].filter(Boolean).join(";")}"`;
  });
  if (!tag.includes("data-provenance=")) tag = tag.replace(needle, `${needle} data-provenance="${kind}" data-declared="${text.replace(/"/g, "&quot;")}"`);
  if (axes.length === 2) tag = tag.replace('data-axis="unresolved"', 'data-axis="both"');
  return html.slice(0, tagStart) + tag + html.slice(tagEnd);
}

export function applyKept(html, projected, arm) {
  let out = html.replace('data-draw="', `data-arm="${arm}" data-draw="`);
  out = out.replaceAll('data-role="label"', 'data-role="item"').replaceAll('data-role="icon"', 'data-role="item"');
  for (const box of projected.margins.boxes) {
    const parts = [];
    if (box.blockStart) parts.push(`${box.blockStart.property}:${box.blockStart.css}`);
    if (box.blockEnd) parts.push(`${box.blockEnd.property}:${box.blockEnd.css}`);
    out = appendStyle(out, box.id, parts);
  }
  for (const container of projected.flex.containers) {
    if (container.alignItems) out = appendRoleStyle(out, "axis", [`align-items:${container.alignItems.css}`]);
    for (const item of container.items) {
      const parts = [];
      if (item.grow) parts.push(`flex-grow:${item.grow.css}`);
      if (item.shrink) parts.push(`flex-shrink:${item.shrink.css}`);
      if (item.basis) parts.push(`flex-basis:${item.basis.css}`);
      out = appendStyle(out, item.id, parts);
    }
  }
  for (const port of projected.overflow.ports) out = replaceOverflow(out, port.id, port.axes);
  return out;
}

export function drawNeutral(meaning, facts) {
  return drawFacts(meaning, facts);
}

export function drawAddition(meaning, facts, kept, arm) {
  return applyKept(drawNeutral(meaning, facts), project(kept, meaning, arm), arm);
}
