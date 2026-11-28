// Research reader. Neutral facts come from source-model style entries.
// Margins are not collapsed into spacing: the web cell records that loss.
// A missing axis is left missing; the draw does not borrow a computed value.
import { compile } from "../../platform-style-rules/registry.mjs";

const registry = compile();
const blockTags = new Set("address article aside blockquote dd div dl dt fieldset figcaption figure footer form h1 h2 h3 h4 h5 h6 header hgroup hr li main nav ol p pre section table ul".split(" "));

function stylesOf(node) {
  const map = new Map();
  for (const item of node?.style || []) if (!map.has(item.property)) map.set(item.property, item);
  return map;
}
function keyword(map, property) {
  const item = map.get(property);
  return item?.value?.kind === "keyword" ? item.value.value : null;
}
function numberValue(map, property) {
  const item = map.get(property);
  return item?.value?.kind === "number" && typeof item.value.value === "number" ? item.value.value : null;
}
function lengthValue(map, property) {
  const item = map.get(property);
  const value = item?.value;
  if (value?.kind !== "length" || typeof value.value !== "number") return null;
  if (value.unit === "px") return value.value;
  if (value.unit === "percent") return { unit: "percent", value: value.value };
  return null;
}
function colorValue(map, property) {
  const item = map.get(property);
  const value = item?.value?.kind === "color" ? item.value.value : null;
  return typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value) ? value.toLowerCase() : null;
}
function provenance(item) {
  if (!item?.from) return null;
  const location = item.from.location || {};
  return { text: item.from.text || "", file: location.file || null, line: location.line || null, column: location.column || null };
}
function textOf(node) {
  const parts = [];
  for (const child of node?.children || []) {
    if (child.kind !== "text") continue;
    for (const part of child.parts || []) if (part.kind === "literal" && typeof part.value === "string") parts.push(part.value);
  }
  return parts.join("");
}
function located(map, property) {
  const item = map.get(property);
  return item ? { property, value: item.value, provenance: provenance(item) } : null;
}

function boxOf(node) {
  const map = stylesOf(node);
  return {
    id: node.id,
    tag: node.tag || null,
    text: textOf(node),
    width: lengthValue(map, "width"),
    height: lengthValue(map, "height"),
    background: colorValue(map, "background"),
    position: keyword(map, "position"),
    left: typeof lengthValue(map, "left") === "number" ? lengthValue(map, "left") : null,
    top: typeof lengthValue(map, "top") === "number" ? lengthValue(map, "top") : null,
    provenance: {
      width: provenance(map.get("width")),
      height: provenance(map.get("height")),
      background: provenance(map.get("background")),
      position: provenance(map.get("position")),
      left: provenance(map.get("left")),
      top: provenance(map.get("top")),
    },
    children: [],
  };
}

function treeOf(node) {
  const box = boxOf(node);
  for (const child of node.children || []) if (child.kind === "element") box.children.push(treeOf(child));
  return box;
}

function walk(node, visit) {
  if (!node || node.kind !== "element") return;
  visit(node);
  for (const child of node.children || []) walk(child, visit);
}

function seal(partial) {
  const extracted = registry.extract({
    platform: "web",
    operation: partial.operation,
    values: partial.fields,
    location: partial.location,
  });
  const lowered = extracted.meaning ? registry.lower(extracted, "web") : { diagnostics: extracted.diagnostics || [] };
  return {
    meaning: partial.meaning,
    operation: partial.operation,
    fields: extracted.fields || {},
    losses: partial.losses || [],
    geometry: partial.geometry || null,
    location: partial.location,
    draw: lowered.operation || null,
    diagnostics: lowered.diagnostics || [],
  };
}

function locationFrom(map, properties) {
  for (const property of properties) {
    const item = map.get(property);
    if (item?.from?.location) return { file: item.from.location.file, line: item.from.location.line, column: item.from.location.column };
  }
  return { file: "<model>", line: 1, column: 1 };
}

function readFlex(node) {
  const map = stylesOf(node);
  if (keyword(map, "display") !== "flex") return null;
  const direction = keyword(map, "direction");
  const axis = direction === "row" ? "horizontal" : direction === "column" ? "vertical" : null;
  const gap = lengthValue(map, "gap");
  const spacing = typeof gap === "number" ? gap : null;
  const losses = [];
  if (!axis) losses.push({ code: "axis-not-declared", detail: "flex container has no row or column direction" });
  if (spacing == null) losses.push({ code: "spacing-not-declared", detail: "no px gap on the flex container" });
  const dropped = [];
  const consider = (owner) => {
    const styles = stylesOf(owner);
    for (const property of ["grow", "shrink", "flexBasis", "alignItems"]) {
      const found = located(styles, property);
      if (found) dropped.push({ id: owner.id, ...found });
    }
  };
  consider(node);
  for (const child of node.children || []) if (child.kind === "element") consider(child);
  if (dropped.length) losses.push({ code: "flex-basis-and-shrink", detail: "grow, shrink, basis and alignment stay out of the neutral fields", declarations: dropped });
  return seal({
    meaning: "layout.axis",
    operation: "display:flex",
    fields: {
      children: (node.children || []).filter((child) => child.kind === "element").map((child) => child.id),
      ...(axis ? { axis } : {}),
      ...(spacing == null ? {} : { spacing }),
    },
    losses,
    geometry: treeOf(node),
    location: locationFrom(map, ["display", "direction", "gap"]),
  });
}

function readScroll(node) {
  const map = stylesOf(node);
  const item = map.get("overflowX") || map.get("overflowY");
  if (!item) return null;
  const text = item.from?.text || "";
  const keywordValue = item.value?.kind === "keyword" ? item.value.value : null;
  if (!["auto", "scroll", "hidden"].includes(keywordValue)) return null;
  let axis = null;
  if (/^overflow-x\s*:/.test(text)) axis = "horizontal";
  else if (/^overflow-y\s*:/.test(text)) axis = "vertical";
  const losses = [{
    code: "overflow-policy",
    detail: axis
      ? `longhand ${text.trim()} is read as overflow:auto; the keyword is not a neutral field`
      : `shorthand ${text.trim()} names both axes, and the model kept only ${item.property}`,
    provenance: provenance(item),
  }];
  if (!axis) losses.push({ code: "axis-unresolved", detail: "one axis field cannot represent a two-axis shorthand" });
  const child = (node.children || []).find((entry) => entry.kind === "element");
  const childBox = child ? boxOf(child) : null;
  const content = {};
  if (typeof childBox?.width === "number") content.width = childBox.width;
  if (typeof childBox?.height === "number") content.height = childBox.height;
  losses.push({ code: "offset-not-declared", detail: "the model has no scroll offset" });
  const margin = located(map, "marginTop") || located(map, "marginBottom") || located(map, "marginLeft") || located(map, "marginRight");
  if (margin) losses.push({ code: "margin-not-a-scroll-field", detail: "port margin is not axis, offset or content", declaration: margin });
  const fields = { content };
  if (axis) fields.axis = axis;
  return seal({
    meaning: "scroll.axis",
    operation: "overflow:auto",
    fields,
    losses,
    geometry: treeOf(node),
    location: locationFrom(map, ["overflowX", "overflowY"]),
  });
}

function readPaint(root) {
  const nodes = [];
  walk(root, (node) => {
    const z = numberValue(stylesOf(node), "zIndex");
    if (Number.isInteger(z)) nodes.push({ id: node.id, z, provenance: provenance(stylesOf(node).get("zIndex")) });
  });
  if (!nodes.length) return [];
  const depth = Object.fromEntries(nodes.map((node) => [node.id, node.z]));
  return [seal({
    meaning: "paint.order",
    operation: "z-index",
    fields: { children: nodes.map((node) => node.id), depth },
    losses: [{ code: "context-isolation", detail: "depth has no separate context flag; the draw keeps the element tree so a parent depth can isolate its descendants", declarations: nodes }],
    geometry: treeOf(root),
    location: nodes[0].provenance || { file: "<model>", line: 1, column: 1 },
  })];
}

function readInline(node) {
  const children = (node.children || []).filter((child) => child.kind === "element");
  if (children.length < 2) return null;
  const runs = [];
  let marks = 0;
  let texts = 0;
  for (const child of children) {
    const map = stylesOf(child);
    const display = keyword(map, "display");
    const text = textOf(child);
    if (display === "inline-block" && !text) {
      marks += 1;
      runs.push({
        kind: "mark",
        id: child.id,
        width: lengthValue(map, "width"),
        height: lengthValue(map, "height"),
        background: colorValue(map, "background"),
        provenance: provenance(map.get("display")),
      });
    } else if (text) {
      texts += 1;
      runs.push({ kind: "text", id: child.id, text, provenance: child.location || null });
    }
  }
  if (!runs.length || (!marks && !texts)) return null;
  const map = stylesOf(node);
  const direction = keyword(map, "direction");
  const losses = [{ code: "anonymous-boxes", detail: "text sits in wrapper elements; the runs flatten those wrappers" }];
  if (direction !== "ltr" && direction !== "rtl") losses.push({ code: "direction-not-declared", detail: "no direction keyword on the inline container" });
  const fields = { runs };
  if (direction === "ltr" || direction === "rtl") fields.direction = direction;
  return seal({
    meaning: "flow.inline",
    operation: "inline-formatting-context",
    fields,
    losses,
    geometry: treeOf(node),
    location: runs.find((run) => run.kind === "mark")?.provenance || locationFrom(map, ["width"]),
  });
}

function readBlock(node) {
  const map = stylesOf(node);
  const display = keyword(map, "display");
  if (display === "flex" || display === "grid") return null;
  const children = (node.children || []).filter((child) => child.kind === "element");
  if (children.length < 2) return null;
  if (display !== "block" && !blockTags.has(node.tag)) return null;
  for (const child of children) {
    const childStyles = stylesOf(child);
    const childDisplay = keyword(childStyles, "display");
    if (childDisplay === "inline-block" || childDisplay === "inline") return null;
    if (keyword(childStyles, "position") === "absolute") return null;
    if (!blockTags.has(child.tag) && childDisplay !== "block") return null;
  }
  const gap = lengthValue(map, "gap");
  const rowGap = lengthValue(map, "rowGap");
  const spacing = typeof gap === "number" ? gap : typeof rowGap === "number" ? rowGap : null;
  const margins = [];
  for (const child of children) {
    const childStyles = stylesOf(child);
    for (const property of ["marginTop", "marginBottom", "marginLeft", "marginRight"]) {
      const found = located(childStyles, property);
      if (found) margins.push({ id: child.id, ...found });
    }
  }
  const losses = [];
  if (spacing == null) losses.push({ code: "spacing-not-declared", detail: "no single px gap or row-gap on the block container" });
  if (margins.length) losses.push({ code: "margin-collapse", detail: "adjacent margins are not rewritten into spacing", declarations: margins });
  if (display !== "block") losses.push({ code: "display-block-not-declared", detail: `tag ${node.tag} is a block element and no display keyword overrides it` });
  const fields = { children: children.map((child) => child.id) };
  if (spacing != null) fields.spacing = spacing;
  return seal({
    meaning: "flow.block",
    operation: display === "block" ? "display:block" : "display:block",
    fields,
    losses,
    geometry: treeOf(node),
    location: locationFrom(map, ["display", "gap", "rowGap"]),
  });
}

export function readModel(model, meaning) {
  const facts = [];
  for (const component of model.components || []) {
    const root = component.root;
    if (meaning === "paint.order") facts.push(...readPaint(root));
    else walk(root, (node) => {
      const found = meaning === "layout.axis" ? readFlex(node)
        : meaning === "scroll.axis" ? readScroll(node)
        : meaning === "flow.inline" ? readInline(node)
        : meaning === "flow.block" ? readBlock(node)
        : null;
      if (found) facts.push(found);
    });
  }
  return facts;
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

export function sourceRemoval(model, meaning) {
  const copy = clone(model);
  const walkNode = (node) => {
    if (!node || typeof node !== "object") return;
    if (meaning === "flow.inline" && Array.isArray(node.children)) {
      node.children = node.children.filter((child) => {
        if (child.kind !== "element") return true;
        const display = (child.style || []).find((item) => item.property === "display");
        const inlineBlock = display?.value?.kind === "keyword" && display.value.value === "inline-block";
        const hasText = (child.children || []).some((entry) => entry.kind === "text");
        return !(inlineBlock && !hasText);
      });
    }
    if (Array.isArray(node.style)) {
      const drop = meaning === "flow.block" ? ["gap", "rowGap", "marginTop", "marginBottom", "marginLeft", "marginRight"]
        : meaning === "layout.axis" ? ["direction"]
        : meaning === "scroll.axis" ? ["overflowX", "overflowY"]
        : meaning === "paint.order" ? ["zIndex"]
        : [];
      node.style = node.style.filter((item) => !drop.includes(item.property));
    }
    for (const child of node.children || []) walkNode(child);
    for (const component of node.components || []) walkNode(component.root);
  };
  for (const component of copy.components || []) walkNode(component.root);
  return copy;
}

export function withField(fact, name, value) {
  const fields = { ...fact.fields, [name]: value };
  return seal({ ...fact, fields, losses: [...(fact.losses || []), { code: "declared-alternate", detail: `${name} replaced on the plan only` }] });
}

export function withoutField(fact, name) {
  const fields = { ...fact.fields };
  delete fields[name];
  return seal({ ...fact, fields, losses: [...(fact.losses || []), { code: "removed-plan-field", detail: name }] });
}
