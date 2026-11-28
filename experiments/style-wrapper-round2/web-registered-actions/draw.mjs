// Paint lowered buttons and links.
// Reads operation and fields only. Source, captions, and platform residuals are not paint inputs.

const BUTTON = "button";
const LINK = "link";
const BUTTON_FIELDS = ["label", "enabled", "action"];
const LINK_FIELDS = ["destination", "arguments"];

function tagOf(element) {
  if (typeof element?.tag === "string") return element.tag.toLowerCase();
  if (typeof element?.tagName === "string") return element.tagName.toLowerCase();
  return "";
}

function modelId(element) {
  if (!element) return null;
  if (element.dataset && typeof element.dataset.modelNode === "string") return element.dataset.modelNode;
  if (element.getAttribute) {
    const value = element.getAttribute("data-model-node");
    if (value) return value;
  }
  return null;
}

function own(object, key) {
  return Object.hasOwn(object || {}, key);
}

function paintButton(element, planNode) {
  const fields = planNode.fields || {};
  for (const key of Object.keys(fields)) {
    if (!BUTTON_FIELDS.includes(key)) return { ok: false, reason: "field outside the lowered contract: " + key };
  }
  if (own(fields, "label")) {
    if (typeof fields.label !== "string") return { ok: false, reason: "label is not a string" };
    element.textContent = fields.label;
  }
  if (own(fields, "enabled")) {
    if (typeof fields.enabled !== "boolean") return { ok: false, reason: "enabled is not a boolean" };
    element.disabled = fields.enabled === false;
    if (element.disabled) element.setAttribute?.("disabled", "");
    else element.removeAttribute?.("disabled");
  }
  if (own(fields, "action")) {
    if (typeof fields.action !== "string") return { ok: false, reason: "action is not a string" };
    if (element.dataset) element.dataset.action = fields.action;
    else element.setAttribute?.("data-action", fields.action);
  }
  return { ok: true };
}

function paintLink(element, planNode, options) {
  const fields = planNode.fields || {};
  for (const key of Object.keys(fields)) {
    if (!LINK_FIELDS.includes(key)) return { ok: false, reason: "field outside the lowered contract: " + key };
  }
  if (own(fields, "destination")) {
    if (typeof fields.destination !== "string") return { ok: false, reason: "destination is not a string" };
    if (element.dataset) element.dataset.destination = fields.destination;
    else element.setAttribute?.("data-destination", fields.destination);
    if (options.exposeHref === true) element.setAttribute?.("href", fields.destination);
  }
  if (own(fields, "arguments")) {
    if (!fields.arguments || typeof fields.arguments !== "object" || Array.isArray(fields.arguments)) {
      return { ok: false, reason: "arguments are not an object" };
    }
    const encoded = JSON.stringify(fields.arguments);
    if (element.dataset) element.dataset.arguments = encoded;
    else element.setAttribute?.("data-arguments", encoded);
  }
  return { ok: true };
}

function paint(element, planNode, options) {
  if (planNode.operation === BUTTON && tagOf(element) === "button") return paintButton(element, planNode);
  if (planNode.operation === LINK && tagOf(element) === "a") return paintLink(element, planNode, options);
  return { ok: true, skipped: true };
}

export function applyCard(rootElement, plan, options = {}) {
  if (!rootElement) return { applied: false, reason: "missing card root" };
  const byId = new Map((plan?.nodes || []).map((node) => [node.id, node]));
  const painted = [];
  const skipped = [];

  function walk(element) {
    const id = modelId(element);
    const planNode = id ? byId.get(id) : undefined;
    if (planNode) {
      if (planNode.supported === false || !planNode.operation) skipped.push(planNode.id);
      else {
        const result = paint(element, planNode, options);
        if (!result.ok) return result;
        if (result.skipped) skipped.push(planNode.id);
        else painted.push(planNode.id);
      }
    }
    for (const child of [...(element.children || [])]) {
      const step = walk(child);
      if (step && step.ok === false) return step;
    }
    return { ok: true };
  }

  const step = walk(rootElement);
  if (!step.ok) return { applied: false, reason: step.reason };
  return { applied: true, painted, skipped };
}

export function applyDeclarations(element, declarations) {
  const applied = [];
  const refused = [];
  if (!element?.style?.setProperty) return { ok: false, reason: "node has no style", applied, refused };
  for (const decl of declarations || []) {
    const property = decl?.property;
    const value = decl?.value;
    if (decl?.claimed !== true || typeof property !== "string" || typeof value !== "string" || property === "text-decoration" || property === "text-decoration-line") {
      refused.push(property ?? null);
      continue;
    }
    element.style.setProperty(property, value);
    applied.push(property);
  }
  return { ok: true, applied, refused };
}
