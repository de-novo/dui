// Researcher replay. Typed label, enabled, destination and argument facts,
// plus a measurement frame and physical-margin recovery. Unsupported facts
// are losses. Source paths stay out of href, so a document cannot navigate
// by itself. No fixture names and no measured pixels.

export const MEASUREMENT_FRAME =
  "*{box-sizing:border-box}html,body{margin:0;background:#fff}body{font:16px system-ui,sans-serif}";

const RESOURCE_TAGS = new Set([
  "script", "iframe", "object", "embed", "link", "meta", "base", "form", "img", "video", "audio", "source",
]);

const LONGHAND = {
  background: "background-color",
  direction: "flex-direction",
  wrap: "flex-wrap",
  grow: "flex-grow",
  shrink: "flex-shrink",
  paddingStart: "padding-inline-start",
  paddingEnd: "padding-inline-end",
  marginStart: "margin-inline-start",
  marginEnd: "margin-inline-end",
};

const PHYSICAL_MARGIN = /^(margin-(?:top|right|bottom|left))\s*:\s*([^;]+?)\s*;?$/i;
const LENGTH_VALUE = /^(?:0|-?\d+(?:\.\d+)?(?:px|em|rem|%|pt)|auto)$/;
const LOCAL_ACTION = /^[A-Za-z][A-Za-z0-9-]*$/;

export function selectComponent(model) {
  const id = model?.screens?.[0]?.component || model?.components?.[0]?.id;
  return (model?.components || []).find((component) => component.id === id) || null;
}

function walk(node, visit) {
  if (!node || typeof node !== "object") return;
  visit(node);
  for (const child of node.children || []) walk(child, visit);
}

function cssValue(value) {
  if (!value || typeof value !== "object") return undefined;
  if (value.kind === "token") return value.resolved ? cssValue(value.resolved) : undefined;
  if (value.kind === "length") {
    if (!Number.isFinite(value.value)) return undefined;
    const unit = { percent: "%", dp: "px", pt: "px" }[value.unit ?? ""] ?? value.unit;
    if (!unit) return undefined;
    return String(value.value) + unit;
  }
  if (value.kind === "number" || value.kind === "color") return String(value.value);
  if (value.kind === "keyword") {
    const keywords = {
      spaceBetween: "space-between",
      spaceAround: "space-around",
      spaceEvenly: "space-evenly",
      fill: "100%",
      fit: "fit-content",
    };
    return keywords[String(value.value)] ?? String(value.value);
  }
  return undefined;
}

function defaultSupports(property, value) {
  if (!/^[a-z-]+$/.test(property)) return false;
  if (/[{}<>]|url\(|expression\(/i.test(String(value))) return false;
  return true;
}

function escapeText(value) {
  return String(value).replace(/[&<>]/g, (ch) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[ch]);
}

function escapeAttr(value) {
  return String(value).replace(/[&"<>]/g, (ch) => ({ "&": "&amp;", "\"": "&quot;", "<": "&lt;", ">": "&gt;" })[ch]);
}

function literalLabel(node, losses) {
  let text = "";
  let unsupported = false;
  walk(node, (current) => {
    if (current.kind !== "text") return;
    for (const part of current.parts || []) {
      if (part.kind === "literal" && (typeof part.value === "string" || typeof part.value === "number")) text += String(part.value);
      else unsupported = true;
    }
  });
  if (unsupported) {
    losses.push({ code: "label-unsupported", node: node.id });
    return null;
  }
  return text;
}

function readEnabled(node, losses) {
  const prop = node.props?.disabled;
  if (!prop) return true;
  if (prop.kind === "literal" && typeof prop.value === "boolean") return !prop.value;
  losses.push({ code: "enabled-unsupported", node: node.id });
  return null;
}

function readAction(node, losses) {
  const prop = node.props?.action;
  if (!prop) {
    losses.push({ code: "action-not-authored", node: node.id });
    return null;
  }
  if (prop.kind === "literal" && typeof prop.value === "string" && LOCAL_ACTION.test(prop.value)) return prop.value;
  losses.push({ code: "action-unsupported", node: node.id });
  return null;
}

function parseLocalDestination(value) {
  if (typeof value !== "string" || value.length === 0) return { loss: "destination-absent" };
  if (/^[a-z][a-z0-9+.-]*:/i.test(value) || value.startsWith("//")) return { loss: "destination-external" };
  if (!value.startsWith("/")) return { loss: "destination-unsupported" };
  let url;
  try {
    url = new URL(value, "http://local.invalid");
  } catch {
    return { loss: "destination-unparsed" };
  }
  if (url.origin !== "http://local.invalid") return { loss: "destination-external" };
  const destination = url.pathname + url.search + url.hash;
  if (destination !== value) return { loss: "destination-unsupported" };
  const args = {};
  let authored = false;
  for (const [key, item] of url.searchParams) {
    if (Object.hasOwn(args, key)) return { loss: "arguments-unsupported", destination };
    args[key] = item;
    authored = true;
  }
  return {
    destination,
    arguments: authored ? args : null,
    argumentsStatus: authored ? "authored" : "absent",
  };
}

function readArguments(node, parsed, losses) {
  const prop = node.props?.arguments;
  if (!prop) {
    if (parsed?.argumentsStatus === "authored") return { arguments: parsed.arguments, argumentsStatus: "authored" };
    losses.push({ code: "arguments-not-authored", node: node.id });
    return { arguments: null, argumentsStatus: "absent" };
  }
  if (prop.kind !== "literal" || !prop.value || typeof prop.value !== "object" || Array.isArray(prop.value)) {
    losses.push({ code: "arguments-unsupported", node: node.id });
    return { arguments: null, argumentsStatus: "unsupported" };
  }
  const args = {};
  for (const [key, item] of Object.entries(prop.value)) {
    if (typeof item !== "string" && typeof item !== "number" && typeof item !== "boolean") {
      losses.push({ code: "arguments-unsupported", node: node.id });
      return { arguments: null, argumentsStatus: "unsupported" };
    }
    args[key] = item;
  }
  return { arguments: args, argumentsStatus: "authored" };
}

function destinationSources(node, edges) {
  const matching = edges.filter((edge) => edge && edge.kind === "link" && edge.from === node.id);
  let fromEdge = null;
  let edgeLoss = null;
  if (matching.length > 1) edgeLoss = "destination-ambiguous";
  else if (matching.length === 1) {
    const to = matching[0].to;
    if (!to || to.kind !== "route" || typeof to.route !== "string") edgeLoss = "destination-unsupported";
    else fromEdge = to.route;
  }
  const href = node.props?.href;
  let fromHref = null;
  let hrefLoss = null;
  if (href) {
    if (href.kind === "literal" && typeof href.value === "string") fromHref = href.value;
    else hrefLoss = "destination-unsupported";
  }
  return { fromEdge, fromHref, edgeLoss, hrefLoss };
}

export function readFacts(model) {
  const losses = [];
  const controls = [];
  const links = [];
  const component = selectComponent(model);
  const edges = Array.isArray(model?.edges) ? model.edges : [];
  if (!component) {
    losses.push({ code: "component-missing" });
    return { controls, links, losses };
  }
  walk(component.root, (node) => {
    if (node.kind !== "element") return;
    for (const [name, prop] of Object.entries(node.props || {})) {
      if (name === "disabled" || name === "href" || name === "action" || name === "arguments") continue;
      losses.push({ code: "prop-unsupported", node: node.id, name, kind: prop?.kind || null });
    }
    if (node.tag === "button") {
      controls.push({
        id: node.id,
        label: literalLabel(node, losses),
        enabled: readEnabled(node, losses),
        action: readAction(node, losses),
      });
    }
    const source = destinationSources(node, edges);
    const isLink = node.tag === "a" || source.fromEdge !== null || source.edgeLoss !== null;
    if (!isLink) return;
    if (source.edgeLoss) losses.push({ code: source.edgeLoss, node: node.id });
    if (source.hrefLoss) losses.push({ code: source.hrefLoss, node: node.id });
    if (source.fromEdge && source.fromHref && source.fromEdge !== source.fromHref) {
      losses.push({ code: "destination-conflict", node: node.id });
      links.push({
        id: node.id,
        label: literalLabel(node, losses),
        destination: null,
        arguments: null,
        argumentsStatus: "unsupported",
        local: false,
      });
      return;
    }
    const raw = source.fromEdge || source.fromHref;
    if (!raw) {
      losses.push({ code: "destination-absent", node: node.id });
      links.push({
        id: node.id,
        label: literalLabel(node, losses),
        destination: null,
        arguments: null,
        argumentsStatus: "absent",
        local: false,
      });
      return;
    }
    const parsed = parseLocalDestination(raw);
    if (parsed.loss) {
      losses.push({ code: parsed.loss, node: node.id });
      links.push({
        id: node.id,
        label: literalLabel(node, losses),
        destination: null,
        arguments: null,
        argumentsStatus: parsed.loss.startsWith("arguments") ? "unsupported" : "absent",
        local: false,
      });
      return;
    }
    const args = readArguments(node, parsed, losses);
    links.push({
      id: node.id,
      label: literalLabel(node, losses),
      destination: parsed.destination,
      arguments: args.arguments,
      argumentsStatus: args.argumentsStatus,
      local: true,
    });
  });
  return { controls, links, losses };
}

function physicalMargin(decl) {
  if (decl?.value?.kind !== "unresolved") return null;
  const text = String(decl.from?.text || decl.value?.text || "").trim();
  if (!text) return null;
  if (/!important/i.test(text)) return { important: true, text };
  const match = text.match(PHYSICAL_MARGIN);
  if (!match) return null;
  const property = match[1].toLowerCase();
  const value = match[2].trim();
  if (!LENGTH_VALUE.test(value)) return { invalid: true, property, text };
  return { property, value, text };
}

function styleDeclarations(node, ctx, supports) {
  const applied = [];
  const seen = new Set();
  for (const decl of node.style || []) {
    if (decl.when) {
      ctx.losses.push({ code: "conditional-unsupported", node: node.id, text: decl.from?.text || decl.property });
      continue;
    }
    const physical = physicalMargin(decl);
    if (physical) {
      if (physical.important || physical.invalid) {
        ctx.losses.push({
          code: physical.important ? "physical-margin-important-unsupported" : "physical-margin-unsupported",
          node: node.id,
          text: physical.text,
        });
        continue;
      }
      const key = physical.property + ":" + physical.value;
      if (seen.has(key)) continue;
      seen.add(key);
      if (!supports(physical.property, physical.value)) {
        ctx.losses.push({ code: "physical-margin-unsupported", node: node.id, property: physical.property });
        continue;
      }
      applied.push({ prop: physical.property, value: physical.value, source: "physical-margin" });
      ctx.recovered.push({ node: node.id, property: physical.property, value: physical.value, text: physical.text });
      continue;
    }
    if (decl.value?.kind === "unresolved") {
      ctx.losses.push({ code: "declaration-unsupported", node: node.id, text: decl.from?.text || decl.value?.text || decl.property });
      continue;
    }
    const property = LONGHAND[decl.property] || String(decl.property || "").replace(/[A-Z]/g, (ch) => "-" + ch.toLowerCase());
    const value = cssValue(decl.value);
    if (!value || !supports(property, value)) {
      ctx.losses.push({ code: "declaration-unsupported", node: node.id, property });
      continue;
    }
    applied.push({ prop: property, value, source: "authored" });
  }
  for (const item of node.unresolvedStyle || []) {
    ctx.losses.push({ code: "selector-unresolved", node: node.id, text: item.text });
  }
  return applied;
}

function renderNode(node, ctx, supports) {
  if (!node) return "";
  if (node.kind === "text") {
    let text = "";
    for (const part of node.parts || []) {
      if (part.kind === "literal" && (typeof part.value === "string" || typeof part.value === "number")) text += escapeText(part.value);
    }
    return text;
  }
  if (node.kind !== "element") {
    ctx.losses.push({ code: "node-unsupported", node: node.id, kind: node.kind });
    return "";
  }
  if (!node.tag || RESOURCE_TAGS.has(node.tag) || !/^[a-z][a-z0-9]*$/.test(node.tag)) {
    ctx.losses.push({ code: "tag-unsupported", node: node.id, tag: node.tag || null });
    return "";
  }
  const style = styleDeclarations(node, ctx, supports);
  const attrs = [`data-model-node="${escapeAttr(node.id)}"`];
  if (node.tag === "button") {
    const fact = ctx.facts.controls.find((item) => item.id === node.id);
    if (fact && fact.enabled === false) attrs.push("disabled");
    if (fact && fact.enabled !== null && fact.enabled !== undefined) attrs.push(`data-enabled="${fact.enabled ? "true" : "false"}"`);
    if (fact?.action) attrs.push(`data-action="${escapeAttr(fact.action)}"`);
  }
  if (node.tag === "a") {
    const fact = ctx.facts.links.find((item) => item.id === node.id);
    if (fact?.local && fact.destination) {
      attrs.push(`data-destination="${escapeAttr(fact.destination)}"`);
      if (fact.arguments) attrs.push(`data-arguments="${escapeAttr(JSON.stringify(fact.arguments))}"`);
      if (!style.some((item) => item.prop === "text-decoration" || item.prop === "text-decoration-line")) {
        style.push({ prop: "text-decoration", value: "underline", source: "ua-hyperlink" });
      }
    }
  }
  if (style.length) attrs.push(`style="${escapeAttr(style.map((item) => item.prop + ":" + item.value).join(";"))}"`);
  const children = (node.children || []).map((child) => renderNode(child, ctx, supports)).join("");
  return `<${node.tag} ${attrs.join(" ")}>${children}</${node.tag}>`;
}

export function renderNeutral(model, options = {}) {
  const supports = options.supports || defaultSupports;
  const facts = readFacts(model);
  const ctx = { losses: [...facts.losses], recovered: [], facts };
  const component = selectComponent(model);
  const body = component ? renderNode(component.root, ctx, supports) : "";
  const html = "<!doctype html><html><head><meta charset=\"utf-8\">"
    + "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src 'none'; base-uri 'none'; form-action 'none'\">"
    + "<style>" + MEASUREMENT_FRAME + "</style></head><body>" + body + "</body></html>";
  return { html, facts, losses: ctx.losses, recovered: ctx.recovered };
}

export function shareCaptions(model, caption) {
  const copy = structuredClone(model);
  const component = selectComponent(copy);
  if (!component || typeof caption !== "string") return copy;
  walk(component.root, (node) => {
    if (node.kind !== "element" || node.tag !== "a") return;
    node.children = [{ kind: "text", id: node.id + ":caption", parts: [{ kind: "literal", value: caption }] }];
  });
  return copy;
}
