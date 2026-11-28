// Native web draw for the lowered facts. The browser resolves percentages,
// em, rem, vw, and the CSS-wide policies. A length whose unit and reference
// disagree is not converted to a pixel value.

const NATURAL = { "%": "containing", em: "containing", rem: "root", vw: "viewport", px: "absolute" };
const POLICIES = new Set(["initial", "inherit", "unset", "revert"]);

export function serializeLength(fields) {
  if (!fields || typeof fields.value !== "number" || !fields.unit || !fields.reference) return null;
  if (NATURAL[fields.unit] !== fields.reference) return null;
  return fields.unit === "%" ? `${fields.value}%` : `${fields.value}${fields.unit}`;
}

function find(doc, binding) {
  if (!binding?.nodeId) return null;
  return doc.querySelector(`[data-model-node="${CSS.escape(binding.nodeId)}"]`);
}

function applyVisual(doc, visual) {
  const el = visual.nodeId ? find(doc, visual) : null;
  if (!el) return { applied: false, nodeId: visual.nodeId || null, property: visual.property };
  el.style.setProperty(visual.property, visual.value);
  return { applied: true, nodeId: visual.nodeId, property: visual.property, value: visual.value };
}

function applyFact(doc, fact, tagVisuals) {
  if (fact.binding?.role === "establish-root") {
    if (fact.fields.unit === "px" && fact.fields.reference === "root") {
      doc.documentElement.style.fontSize = `${fact.fields.value}px`;
      return { applied: true, operation: fact.operation, id: fact.id, value: fact.fields.value + "px" };
    }
    return { applied: false, operation: fact.operation, id: fact.id, diagnostic: "reference-unit-disagreement" };
  }
  const el = find(doc, fact.binding);
  if (!el) return { applied: false, operation: fact.operation, id: fact.id, missing: fact.binding?.nodeId || null };
  if (fact.operation === "resolve-css-length") {
    const css = serializeLength(fact.fields);
    if (!css) return { applied: false, operation: fact.operation, id: fact.id, diagnostic: "reference-unit-disagreement" };
    el.style.setProperty(fact.binding.property, css);
    return { applied: true, operation: fact.operation, id: fact.id, value: css };
  }
  if (fact.operation === "resolve-default") {
    if (!POLICIES.has(fact.fields.policy)) {
      return { applied: false, operation: fact.operation, id: fact.id, diagnostic: "unsupported-declaration" };
    }
    el.style.setProperty(fact.fields.property, fact.fields.policy);
    return { applied: true, operation: fact.operation, id: fact.id, property: fact.fields.property, value: fact.fields.policy };
  }
  if (fact.operation === "positioned-box") {
    const offsets = fact.fields.offsets || {};
    el.style.position = "absolute";
    if (typeof offsets.x === "number") el.style.left = `${offsets.x}px`;
    if (typeof offsets.y === "number") el.style.top = `${offsets.y}px`;
    if (Array.isArray(fact.fields.children) && !fact.fields.children.includes(fact.binding.nodeId)) el.style.display = "none";
    return { applied: true, operation: fact.operation, id: fact.id, offsets };
  }
  if (fact.operation === "shape-text") {
    if (typeof fact.fields.text === "string") {
      for (const node of [...el.childNodes]) if (node.nodeType === 3) node.remove();
      el.prepend(doc.createTextNode(fact.fields.text));
    }
    const font = fact.fields.font || {};
    if (font.size) el.style.fontSize = `${font.size.value}${font.size.unit}`;
    if (font.lineHeight) el.style.lineHeight = `${font.lineHeight.value}${font.lineHeight.unit}`;
    if (fact.fields.direction === "ltr" || fact.fields.direction === "rtl") el.style.direction = fact.fields.direction;
    if (typeof fact.fields.language === "string") el.lang = fact.fields.language;
    return { applied: true, operation: fact.operation, id: fact.id };
  }
  if (fact.operation === "list-boxes") {
    const items = fact.fields.items || [];
    const keys = fact.fields.keys || [];
    const existing = [...el.children].filter((node) => node.tagName === "LI");
    const byKey = new Map();
    existing.forEach((node, index) => {
      const key = node.dataset.key || (keys[index] != null ? String(keys[index]) : "");
      if (!key) return;
      node.dataset.key = key;
      if (!node.dataset.identity) node.dataset.identity = key;
      byKey.set(key, node);
    });
    const ordered = [];
    keys.forEach((key, index) => {
      const id = String(key);
      let node = byKey.get(id);
      if (!node) {
        node = doc.createElement("li");
        node.dataset.key = id;
        for (const visual of tagVisuals || []) {
          if (visual.tag === "li") node.style.setProperty(visual.property, visual.value);
        }
      }
      const text = items[index] == null ? "" : String(items[index]);
      if (node.textContent !== text) node.textContent = text;
      ordered.push(node);
    });
    for (const node of ordered) el.append(node);
    for (const node of [...el.children]) {
      if (node.tagName === "LI" && !ordered.includes(node)) node.remove();
    }
    return {
      applied: true,
      operation: fact.operation,
      id: fact.id,
      identity: ordered.map((node) => ({ key: node.dataset.key, text: node.textContent, identity: node.dataset.identity || null })),
    };
  }
  return { applied: false, operation: fact.operation, id: fact.id, diagnostic: "unsupported-declaration" };
}

export function replay(doc, plan) {
  const visuals = (plan.visuals || []).map((visual) => applyVisual(doc, visual));
  const order = ["establish-root", "resolve-css-length", "resolve-default", "positioned-box", "shape-text", "list-boxes"];
  const facts = [...(plan.facts || [])].sort((a, b) => {
    const ar = a.binding?.role === "establish-root" ? "establish-root" : a.operation;
    const br = b.binding?.role === "establish-root" ? "establish-root" : b.operation;
    return order.indexOf(ar) - order.indexOf(br);
  });
  const applied = facts.map((fact) => applyFact(doc, fact, plan.tagVisuals || []));
  return { visuals, applied };
}

export function readTree(root) {
  const out = [];
  const walk = (el, path) => {
    if (!el || el.nodeType !== 1) return;
    const view = el.ownerDocument.defaultView;
    const rect = el.getBoundingClientRect();
    const style = view.getComputedStyle(el);
    out.push({
      path,
      tag: el.tagName,
      text: [...el.childNodes].filter((node) => node.nodeType === 3).map((node) => node.textContent).join(""),
      modelNode: el.dataset?.modelNode || null,
      key: el.dataset?.key || null,
      identity: el.dataset?.identity || null,
      rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
      computed: {
        display: style.display,
        position: style.position,
        marginTop: style.marginTop,
        marginLeft: style.marginLeft,
        color: style.color,
        fontSize: style.fontSize,
        width: style.width,
        left: style.left,
        top: style.top,
      },
    });
    [...el.children].forEach((child, index) => walk(child, path.concat(index)));
  };
  if (root) walk(root, []);
  return out;
}
