// Generic neutral field wrapper. Reads only frozen literal props
// type, value, defaultValue, placeholder, and disabled.
// Handlers and actions are dropped and never called.
// Focus, selection, caret, composition, and IME are not model fields.

const FIELD_PROPS = ["type", "value", "defaultValue", "placeholder", "disabled"];

function isAction(key) {
  return /^on/i.test(key) || key === "action" || key === "formAction" || key === "formaction";
}

function classify(key, expr) {
  if (isAction(key)) return { bucket: "dropped", reason: "executable handler or action" };
  if (!FIELD_PROPS.includes(key)) return { bucket: "unsupported", reason: "not a frozen field prop" };
  if (!expr || expr.kind !== "literal" || !Object.hasOwn(expr, "value")) {
    return { bucket: "unsupported", reason: "not a frozen literal" };
  }
  if (typeof expr.value === "function") return { bucket: "dropped", reason: "executable value" };
  if (key === "disabled") {
    if (typeof expr.value !== "boolean") return { bucket: "unsupported", reason: "disabled is not a frozen boolean" };
  } else if (typeof expr.value !== "string") {
    return { bucket: "unsupported", reason: "field is not a frozen string" };
  }
  return { bucket: "field", value: expr.value };
}

function walk(node, visit) {
  if (!node) return;
  visit(node);
  for (const child of node.children || []) walk(child, visit);
}

export function readInput(node) {
  const authored = {};
  const unsupported = [];
  const dropped = [];
  for (const [key, expr] of Object.entries(node.props || {})) {
    const found = classify(key, expr);
    if (found.bucket === "field") authored[key] = found.value;
    else if (found.bucket === "dropped") dropped.push({ key, reason: found.reason });
    else unsupported.push({ key, reason: found.reason });
  }
  let value = "";
  let valueFrom = "absent";
  if (Object.hasOwn(authored, "value")) {
    value = authored.value;
    valueFrom = "value";
  } else if (Object.hasOwn(authored, "defaultValue")) {
    value = authored.defaultValue;
    valueFrom = "defaultValue";
  }
  return {
    id: node.id,
    type: Object.hasOwn(authored, "type") ? authored.type : null,
    value,
    valueFrom,
    defaultValue: Object.hasOwn(authored, "defaultValue") ? authored.defaultValue : null,
    placeholder: Object.hasOwn(authored, "placeholder") ? authored.placeholder : null,
    disabled: Object.hasOwn(authored, "disabled") ? authored.disabled : null,
    authored,
    unsupported,
    dropped,
    edits: [],
    unsupportedModel: ["focus", "selection", "caret", "composition", "ime"],
  };
}

export function buildPlan(model) {
  const nodes = [];
  walkModel(model, (node) => {
    if (node.kind === "element" && node.tag === "input") nodes.push(readInput(node));
  });
  return {
    reads: FIELD_PROPS.slice(),
    nodes,
    diagnostics: nodes.flatMap((node) => [
      ...node.unsupported.map((item) => `${node.id} · ${item.key}: ${item.reason}`),
      ...node.dropped.map((item) => `${node.id} · ${item.key}: ${item.reason}`),
    ]),
  };
}

function walkModel(model, visit) {
  for (const component of model.components || []) walk(component.root, visit);
}

function clonePlan(plan) {
  return structuredClone(plan);
}

export function editValue(plan, index, value) {
  if (typeof value !== "string") throw Error("value edit must be a string");
  const next = clonePlan(plan);
  const node = next.nodes[index];
  if (!node) throw Error("missing plan node");
  node.value = value;
  node.edits = [...node.edits, { field: "value", value }];
  return next;
}

export function editDisabled(plan, index, disabled) {
  if (typeof disabled !== "boolean") throw Error("disabled edit must be a boolean");
  const next = clonePlan(plan);
  const node = next.nodes[index];
  if (!node) throw Error("missing plan node");
  node.disabled = disabled;
  node.edits = [...node.edits, { field: "disabled", value: disabled }];
  return next;
}

export function applyPlan(doc, plan) {
  const marks = [...doc.querySelectorAll("small")].filter((el) => el.textContent === "[input]");
  if (marks.length !== plan.nodes.length) {
    return { applied: false, reason: `placeholders ${marks.length} plan ${plan.nodes.length}` };
  }
  plan.nodes.forEach((node, index) => {
    const input = doc.createElement("input");
    if (node.type != null) input.type = node.type;
    input.defaultValue = node.value;
    input.value = node.value;
    if (node.placeholder != null) input.placeholder = node.placeholder;
    if (node.disabled != null) input.disabled = node.disabled;
    input.dataset.modelNode = node.id;
    marks[index].replaceWith(input);
  });
  return { applied: true, count: plan.nodes.length };
}
