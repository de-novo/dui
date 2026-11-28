// Frozen model → registry extract → web lower.
// A literal defaultValue, including "", is a value. A non-literal stays unknown.
// Only the table's text operation is lowered. A non-text input type stays residual.

import { compile } from "../../platform-style-rules/registry.mjs";
import { rules } from "../../platform-style-rules/table.mjs";

const registry = compile();
const row = rules.find((item) => item.id === "control.edit");
if (!row) throw Error("registry has no control.edit");
const cell = row.platforms.web;
if (!cell) throw Error("registry has no web control.edit");

export const table = Object.freeze({
  meaning: row.id,
  fields: Object.freeze([...row.fields]),
  read: cell.read,
  draw: cell.draw,
  loss: cell.loss,
});

if (table.fields.join(",") !== "value,hint,enabled") throw Error("control.edit fields are " + table.fields.join(","));
if (table.read !== "input:text") throw Error("control.edit read is " + table.read);
if (table.draw !== "text-input") throw Error("control.edit draw is " + table.draw);
if (typeof table.loss !== "string" || table.loss.length === 0) throw Error("control.edit loss is empty");

const VALUE = table.fields[0];
const HINT = table.fields[1];
const ENABLED = table.fields[2];

function locationOf(node, componentId) {
  const source = node.location || {};
  return {
    file: source.file || componentId,
    line: source.line || 1,
    column: source.column || 1,
  };
}

function literal(expr) {
  if (!expr || expr.kind !== "literal" || !Object.hasOwn(expr, "value")) return null;
  return expr.value;
}

function isAction(key) {
  return /^on/i.test(key) || key === "action" || key === "formAction" || key === "formaction";
}

function elementChildren(node) {
  return (node.children || []).filter((child) => child && child.kind === "element");
}

function typeOperation(typeValue) {
  if (typeof typeValue === "string" && /^[A-Za-z0-9-]+$/.test(typeValue)) return "input:" + typeValue;
  return "input:unknown";
}

function classify(componentId, node, path) {
  const location = locationOf(node, componentId);
  const props = node.props || {};
  const notes = [];
  const values = {};
  let typeSource = "absent";
  let operation = table.read;

  if (!Object.hasOwn(props, "type")) {
    typeSource = "absent";
    operation = table.read;
  } else {
    const typeValue = literal(props.type);
    if (typeof typeValue !== "string") {
      typeSource = "unknown";
      operation = null;
      notes.push({ code: "runtime-unknown", field: "type", location });
    } else if (typeValue === "text") {
      typeSource = "text";
      operation = table.read;
    } else {
      typeSource = "unsupported";
      operation = null;
      notes.push({ code: "unsupported-input-type", field: "type", detail: typeValue, location });
    }
  }

  let valueFrom = "absent";
  const hasValue = Object.hasOwn(props, "value");
  const hasDefault = Object.hasOwn(props, "defaultValue");
  const valueLiteral = hasValue ? literal(props.value) : undefined;
  const defaultLiteral = hasDefault ? literal(props.defaultValue) : undefined;

  if (hasValue && typeof valueLiteral !== "string") {
    valueFrom = "unknown";
    notes.push({ code: "runtime-unknown", field: VALUE, location });
    if (hasDefault && typeof defaultLiteral === "string") values.defaultValue = defaultLiteral;
    else if (hasDefault) notes.push({ code: "runtime-unknown", field: "defaultValue", location });
  } else if (hasValue) {
    values[VALUE] = valueLiteral;
    valueFrom = "value";
    if (hasDefault && typeof defaultLiteral === "string") values.defaultValue = defaultLiteral;
    else if (hasDefault) notes.push({ code: "runtime-unknown", field: "defaultValue", location });
  } else if (hasDefault && typeof defaultLiteral === "string") {
    values[VALUE] = defaultLiteral;
    values.defaultValue = defaultLiteral;
    valueFrom = "defaultValue";
  } else if (hasDefault) {
    valueFrom = "unknown";
    notes.push({ code: "runtime-unknown", field: "defaultValue", location });
  }

  if (Object.hasOwn(props, "placeholder")) {
    const hintLiteral = literal(props.placeholder);
    if (typeof hintLiteral === "string") values[HINT] = hintLiteral;
    else notes.push({ code: "runtime-unknown", field: HINT, location });
  }

  if (Object.hasOwn(props, "disabled")) {
    const disabledLiteral = literal(props.disabled);
    if (typeof disabledLiteral === "boolean") values[ENABLED] = disabledLiteral === false;
    else notes.push({ code: "runtime-unknown", field: ENABLED, location });
  }

  for (const [key, expr] of Object.entries(props)) {
    if (key === "type" || key === "value" || key === "defaultValue" || key === "placeholder" || key === "disabled") continue;
    if (isAction(key)) {
      notes.push({ code: "dropped-handler", field: key, location });
      continue;
    }
    const found = literal(expr);
    if (typeof found === "string" || typeof found === "boolean" || typeof found === "number") values[key] = found;
    else notes.push({ code: "runtime-unknown", field: key, location });
  }

  const attempted = operation || (typeSource === "unsupported" ? typeOperation(literal(props.type)) : "input:unknown");
  const extracted = registry.extract({
    platform: "web",
    operation: attempted,
    values,
    location,
  });

  const base = {
    id: node.id,
    componentId,
    path,
    location,
    typeSource,
    valueFrom,
    loss: table.loss,
  };

  if (!operation || extracted.meaning !== table.meaning) {
    return {
      ...base,
      supported: false,
      operation: attempted,
      meaning: null,
      fields: {},
      source: { platform: "web", operation: attempted, location, residual: { ...values } },
      diagnostics: [...(extracted.diagnostics || []), ...notes],
    };
  }

  const lowered = registry.lower(extracted, "web");
  return {
    ...base,
    supported: lowered.operation === table.draw,
    operation: lowered.operation || null,
    meaning: extracted.meaning,
    fields: { ...(lowered.fields || {}) },
    source: extracted.source,
    diagnostics: [...(lowered.diagnostics || []), ...notes],
  };
}

export function buildPlan(model, componentId) {
  const component = (model.components || []).find((item) => item.id === componentId);
  if (!component) throw Error("missing component " + componentId);
  const nodes = [];
  function walk(node, path) {
    if (node && node.kind === "element" && node.tag === "input") nodes.push(classify(componentId, node, path));
    elementChildren(node).forEach((child, index) => walk(child, path.concat(index)));
  }
  walk(component.root, []);
  return {
    componentId,
    rootId: component.root.id,
    table: {
      meaning: table.meaning,
      fields: [...table.fields],
      read: table.read,
      draw: table.draw,
      loss: table.loss,
    },
    nodes,
  };
}

export function edit(plan, nodeId, field, value) {
  if (!table.fields.includes(field)) throw Error("unknown field " + field);
  if (field === ENABLED) {
    if (typeof value !== "boolean") throw Error("enabled edit must be a boolean");
  } else if (typeof value !== "string") {
    throw Error(field + " edit must be a string");
  }
  const next = structuredClone(plan);
  const node = next.nodes.find((item) => item.id === nodeId);
  if (!node || !node.supported) throw Error("missing supported node " + nodeId);
  node.fields = { ...node.fields, [field]: value };
  node.edits = [...(node.edits || []), { field, value }];
  return next;
}
