// Paint a lowered text-input inside its own card.
// Reads operation and fields only. A missing field is left unset.

const DRAW = "text-input";
const FIELDS = ["value", "hint", "enabled"];

function modelId(node) {
  if (!node) return null;
  if (node.dataset && node.dataset.modelNode) return node.dataset.modelNode;
  if (node.getAttribute) {
    const value = node.getAttribute("data-model-node");
    if (value) return value;
  }
  return null;
}

function elementKids(node) {
  return [...(node.children || [])];
}

function elementChildren(node) {
  return (node.children || []).filter((child) => child && child.kind === "element");
}

export function findModelNode(doc, id) {
  const start = (doc && doc.body) || (doc && doc.documentElement) || doc;
  function walk(node) {
    if (!node) return null;
    if (modelId(node) === id) return node;
    for (const child of elementKids(node)) {
      const found = walk(child);
      if (found) return found;
    }
    return null;
  }
  return walk(start);
}

function paint(input, planNode) {
  const fields = planNode.fields || {};
  for (const key of Object.keys(fields)) {
    if (!FIELDS.includes(key)) return { ok: false, reason: "field outside the lowered contract: " + key };
  }
  input.type = "text";
  if (Object.hasOwn(fields, "value")) {
    if (typeof fields.value !== "string") return { ok: false, reason: "value is not a string" };
    input.defaultValue = fields.value;
    input.value = fields.value;
  }
  if (Object.hasOwn(fields, "hint")) {
    if (typeof fields.hint !== "string") return { ok: false, reason: "hint is not a string" };
    input.placeholder = fields.hint;
  }
  if (Object.hasOwn(fields, "enabled")) {
    if (typeof fields.enabled !== "boolean") return { ok: false, reason: "enabled is not a boolean" };
    input.disabled = fields.enabled === false;
  }
  input.dataset.modelNode = planNode.id;
  return { ok: true };
}

export function applyCard(doc, rootNode, plan) {
  if (!rootNode || !rootNode.id) return { applied: false, reason: "missing card root" };
  const root = findModelNode(doc, rootNode.id);
  if (!root) return { applied: false, reason: "card root is not in this document" };
  const byId = new Map((plan.nodes || []).map((node) => [node.id, node]));
  const replaced = [];
  const skipped = [];

  function align(modelNode, domNode) {
    if (modelNode.kind === "element" && modelNode.tag === "input") {
      const planNode = byId.get(modelNode.id);
      if (!planNode) return { ok: false, reason: "no plan for " + modelNode.id };
      if (planNode.operation !== DRAW || planNode.supported === false) {
        skipped.push(planNode.id);
        return { ok: true };
      }
      const input = doc.createElement("input");
      const painted = paint(input, planNode);
      if (!painted.ok) return painted;
      const previous = domNode.textContent || "";
      if (!domNode.replaceWith) return { ok: false, reason: "dom node cannot be replaced" };
      domNode.replaceWith(input);
      replaced.push({ id: planNode.id, previous });
      return { ok: true };
    }
    const modelKids = elementChildren(modelNode);
    const domKids = elementKids(domNode);
    if (modelKids.length !== domKids.length) {
      return { ok: false, reason: "structure " + (modelNode.id || "?") + " model " + modelKids.length + " dom " + domKids.length };
    }
    for (let index = 0; index < modelKids.length; index += 1) {
      const step = align(modelKids[index], domKids[index]);
      if (!step.ok) return step;
    }
    return { ok: true };
  }

  const step = align(rootNode, root);
  if (!step.ok) return { applied: false, reason: step.reason };
  return { applied: true, count: replaced.length, replaced, skipped };
}
