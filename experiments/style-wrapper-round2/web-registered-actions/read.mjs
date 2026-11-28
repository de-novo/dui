// Frozen model → registry extract → web lower.
// Drawing reads plan.operation and plan.fields. Source stays on the node and is not a paint input.

import { compile } from "../../platform-style-rules/registry.mjs";
import { rules } from "../../platform-style-rules/table.mjs";

const registry = compile();

function tableFor(id) {
  const row = rules.find((item) => item.id === id);
  if (!row) throw Error("registry has no " + id);
  const cell = row.platforms.web;
  if (!cell) throw Error("registry has no web " + id);
  return Object.freeze({
    meaning: row.id,
    fields: Object.freeze([...row.fields]),
    read: cell.read,
    draw: cell.draw,
    loss: cell.loss,
  });
}

export const actionTable = tableFor("control.action");
export const destinationTable = tableFor("navigation.destination");

if (actionTable.fields.join(",") !== "label,enabled,action") throw Error("control.action fields changed");
if (actionTable.read !== "button" || actionTable.draw !== "button") throw Error("control.action operation changed");
if (destinationTable.fields.join(",") !== "destination,arguments") throw Error("navigation.destination fields changed");
if (destinationTable.read !== "a[href]" || destinationTable.draw !== "link") throw Error("navigation.destination operation changed");

function locationOf(node) {
  const source = node?.location || {};
  const location = {};
  if (typeof source.file === "string") location.file = source.file;
  if (typeof source.line === "number") location.line = source.line;
  if (typeof source.column === "number") location.column = source.column;
  return location;
}

function literal(expr) {
  if (!expr || expr.kind !== "literal" || !Object.hasOwn(expr, "value")) return undefined;
  return expr.value;
}

function elementChildren(node) {
  return (node?.children || []).filter((child) => child && child.kind === "element");
}

function captionOf(node, notes) {
  let text = "";
  let unsupported = false;
  for (const child of node.children || []) {
    if (!child || child.kind !== "text") continue;
    for (const part of child.parts || []) {
      if (part?.kind === "literal" && (typeof part.value === "string" || typeof part.value === "number")) text += String(part.value);
      else unsupported = true;
    }
  }
  if (unsupported) {
    notes.push({ code: "label-unsupported", location: locationOf(node) });
    return null;
  }
  return text;
}

function localDestination(value) {
  if (typeof value !== "string" || value.length === 0) return { code: "destination-absent" };
  if (/^[a-z][a-z0-9+.-]*:/i.test(value) || value.startsWith("//")) return { code: "destination-external" };
  if (!value.startsWith("/")) return { code: "destination-unsupported" };
  let url;
  try {
    url = new URL(value, "http://local.invalid");
  } catch {
    return { code: "destination-unparsed" };
  }
  if (url.origin !== "http://local.invalid") return { code: "destination-external" };
  const destination = url.pathname + url.search + url.hash;
  if (destination !== value) return { code: "destination-unsupported" };
  const args = {};
  for (const [key, item] of url.searchParams) {
    if (Object.hasOwn(args, key)) return { code: "arguments-unsupported" };
    args[key] = item;
  }
  return { destination, arguments: Object.keys(args).length ? args : null };
}

function argumentValue(prop, notes, location) {
  if (!prop) return undefined;
  const value = literal(prop);
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    notes.push({ code: "arguments-unsupported", location });
    return undefined;
  }
  const args = {};
  for (const [key, item] of Object.entries(value)) {
    if (typeof item !== "string" && typeof item !== "number" && typeof item !== "boolean") {
      notes.push({ code: "arguments-unsupported", location });
      return undefined;
    }
    args[key] = item;
  }
  return args;
}

function unresolvedStyle(node, notes) {
  for (const decl of node.style || []) {
    if (decl?.value?.kind !== "unresolved") continue;
    const margin = decl.property === "marginStart" || decl.property === "marginEnd";
    notes.push({
      code: margin ? "physical-margin-unresolved" : "declaration-unresolved",
      property: decl.property,
      text: typeof decl.value.text === "string" ? decl.value.text : null,
      claimed: false,
    });
  }
}

function finish(table, node, path, componentId, values, notes, operation, extra) {
  const location = locationOf(node);
  const extracted = registry.extract({
    platform: "web",
    operation,
    values,
    location,
  });
  const base = {
    id: node.id,
    componentId,
    path,
    location,
    loss: table.loss,
    caption: extra.caption,
    source: extracted.source ? structuredClone(extracted.source) : { platform: "web", operation, location, residual: {} },
    edits: [],
  };
  if (!extra.accept || extracted.meaning !== table.meaning) {
    return {
      ...base,
      supported: false,
      operation: null,
      meaning: extracted.meaning || null,
      fields: {},
      diagnostics: [...(extracted.diagnostics || []), ...notes],
    };
  }
  const lowered = registry.lower(extracted, "web");
  const supported = lowered.operation === table.draw;
  return {
    ...base,
    supported,
    operation: supported ? lowered.operation : null,
    meaning: extracted.meaning,
    fields: supported ? { ...(lowered.fields || {}) } : {},
    platformFields: lowered.platformFields || {},
    diagnostics: [...(lowered.diagnostics || []), ...notes],
  };
}

function classifyButton(componentId, node, path) {
  const notes = [];
  const values = {};
  const caption = captionOf(node, notes);
  if (typeof caption === "string") values[actionTable.fields[0]] = caption;
  if (Object.hasOwn(node.props || {}, "disabled")) {
    const disabled = literal(node.props.disabled);
    if (typeof disabled === "boolean") values[actionTable.fields[1]] = disabled === false;
    else notes.push({ code: "runtime-unknown", field: actionTable.fields[1], location: locationOf(node) });
  }
  if (Object.hasOwn(node.props || {}, "action")) {
    const action = literal(node.props.action);
    if (typeof action === "string" && action.length > 0) values[actionTable.fields[2]] = action;
    else notes.push({ code: "runtime-unknown", field: actionTable.fields[2], location: locationOf(node) });
  } else {
    notes.push({ code: "action-not-authored", location: locationOf(node) });
  }
  unresolvedStyle(node, notes);
  return finish(actionTable, node, path, componentId, values, notes, actionTable.read, { accept: true, caption });
}

function linkEdges(model, nodeId) {
  return (model?.edges || []).filter((edge) => edge && edge.kind === "link" && edge.from === nodeId);
}

function classifyLink(model, componentId, node, path) {
  const notes = [];
  const location = locationOf(node);
  const caption = captionOf(node, notes);
  const edges = linkEdges(model, node.id);
  let edgeRoute = null;
  if (edges.length > 1) notes.push({ code: "destination-ambiguous", location });
  else if (edges.length === 1) {
    const route = edges[0].to;
    if (!route || route.kind !== "route" || typeof route.route !== "string") notes.push({ code: "destination-unsupported", location });
    else edgeRoute = route.route;
  }
  const hrefProp = node.props?.href;
  const href = hrefProp ? literal(hrefProp) : undefined;
  if (hrefProp && typeof href !== "string") {
    notes.push({ code: "runtime-unknown", field: "href", location });
    return finish(destinationTable, node, path, componentId, {}, notes, "a", { accept: false, caption });
  }
  if (typeof href !== "string") {
    notes.push({ code: "missing-href", location, edgeRecorded: edgeRoute !== null });
    return finish(destinationTable, node, path, componentId, {}, notes, "a", { accept: false, caption });
  }
  const parsed = localDestination(href);
  if (parsed.code) {
    notes.push({ code: parsed.code, location });
    return finish(destinationTable, node, path, componentId, {}, notes, destinationTable.read, { accept: false, caption });
  }
  if (edgeRoute !== null && edgeRoute !== parsed.destination) {
    notes.push({ code: "destination-conflict", location });
    return finish(destinationTable, node, path, componentId, {}, notes, destinationTable.read, { accept: false, caption });
  }
  const values = { [destinationTable.fields[0]]: parsed.destination };
  const authoredArgs = argumentValue(node.props?.arguments, notes, location);
  if (authoredArgs) values[destinationTable.fields[1]] = authoredArgs;
  else if (parsed.arguments) values[destinationTable.fields[1]] = parsed.arguments;
  else notes.push({ code: "arguments-not-authored", location });
  unresolvedStyle(node, notes);
  return finish(destinationTable, node, path, componentId, values, notes, destinationTable.read, { accept: true, caption });
}

export function buildPlan(model, componentId) {
  const component = (model?.components || []).find((item) => item.id === componentId);
  if (!component) throw Error("missing component " + componentId);
  const nodes = [];
  function walk(node, path) {
    if (node?.kind === "element" && node.tag === "button") nodes.push(classifyButton(componentId, node, path));
    else if (node?.kind === "element" && (node.tag === "a" || linkEdges(model, node.id).length)) {
      nodes.push(classifyLink(model, componentId, node, path));
    }
    elementChildren(node).forEach((child, index) => walk(child, path.concat(index)));
  }
  walk(component.root, []);
  return {
    componentId,
    rootId: component.root?.id ?? null,
    tables: {
      [actionTable.meaning]: {
        fields: [...actionTable.fields],
        read: actionTable.read,
        draw: actionTable.draw,
        loss: actionTable.loss,
      },
      [destinationTable.meaning]: {
        fields: [...destinationTable.fields],
        read: destinationTable.read,
        draw: destinationTable.draw,
        loss: destinationTable.loss,
      },
    },
    nodes,
  };
}

function requireSupported(plan, nodeId, operation) {
  const next = structuredClone(plan);
  const node = next.nodes.find((item) => item.id === nodeId);
  if (!node || node.supported !== true || node.operation !== operation) throw Error("missing supported node " + nodeId);
  return { next, node };
}

export function flipEnabled(plan, nodeId) {
  const { next, node } = requireSupported(plan, nodeId, actionTable.draw);
  if (typeof node.fields.enabled !== "boolean") throw Error("enabled is not a boolean");
  const source = JSON.stringify(node.source);
  const caption = node.caption;
  const enabled = node.fields.enabled === false;
  node.fields = { ...node.fields, enabled };
  node.edits = [...node.edits, { field: "enabled", value: enabled }];
  if (JSON.stringify(node.source) !== source) throw Error("source changed");
  if (node.caption !== caption) throw Error("caption changed");
  return next;
}

export function swapDestinations(plan) {
  const next = structuredClone(plan);
  const links = next.nodes.filter((item) => item.supported === true && item.operation === destinationTable.draw);
  if (links.length < 2) throw Error("need two destinations");
  const saved = links.map((item) => ({
    destination: item.fields.destination,
    caption: item.caption,
    source: JSON.stringify(item.source),
  }));
  if (saved.some((item) => typeof item.destination !== "string")) throw Error("destination is not a string");
  if (new Set(saved.map((item) => item.destination)).size < 2) throw Error("destinations do not differ");
  for (let index = 0; index < links.length; index += 1) {
    const destination = saved[(index + 1) % saved.length].destination;
    links[index].fields = { ...links[index].fields, destination };
    links[index].edits = [...links[index].edits, { field: "destination", value: destination }];
    if (links[index].caption !== saved[index].caption) throw Error("caption changed");
    if (JSON.stringify(links[index].source) !== saved[index].source) throw Error("source changed");
  }
  return next;
}
