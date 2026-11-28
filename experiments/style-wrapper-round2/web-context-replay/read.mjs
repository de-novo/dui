// Generic reader for five neutral web operations.
// Inputs are a frozen source-model v1 document and the CSS file named by that
// document's file record. The hash must match. Values come from those two
// inputs and from the product card's author stylesheet. Nothing here is a
// measured used value, a fixture id, or a class name from a sample screen.
import { createHash } from "node:crypto";
import {parseArchiveCss} from "../../wrapper-followup/web/source-sheets.mjs";
import { compile } from "../../platform-style-rules/registry.mjs";

const registry = compile();

// The product card writes this author stylesheet in drawModel. It is not part
// of a fixture. A type selector here that the fixture does not declare is
// restored with the CSS-wide revert policy, for every matching element.
export const CARD_AUTHOR_STYLE =
  "*{box-sizing:border-box}body{margin:0;font:16px system-ui,sans-serif}h1,h2,h3,h4,h5,h6,p,pre,ul,ol,dl,dd{margin:0}a{text-decoration:underline}button{font:inherit}";

export const POLICIES = ["initial", "inherit", "unset", "revert"];
export const LENGTH_UNITS = ["%", "em", "rem", "vw", "px"];
export const REFERENCES = ["containing", "root", "viewport", "absolute"];
const INHERITED = new Set(["color", "font-size", "font-family", "line-height", "direction"]);
const NATURAL_REFERENCE = { "%": "containing", em: "containing", rem: "root", vw: "viewport", px: "absolute" };

const PROPERTY_ALIAS = {
  background: "background-color",
  marginTop: "margin-top",
  marginBottom: "margin-bottom",
  marginLeft: "margin-left",
  marginRight: "margin-right",
  marginStart: "margin-inline-start",
  marginEnd: "margin-inline-end",
  fontSize: "font-size",
  lineHeight: "line-height",
  paddingStart: "padding-inline-start",
  paddingEnd: "padding-inline-end",
};

export function sha256(text) {
  return createHash("sha256").update(text).digest("hex");
}

function norm(text) {
  return String(text || "").replace(/;$/, "").replace(/\s+/g, " ").trim().toLowerCase();
}

function cssPropertyName(property) {
  return PROPERTY_ALIAS[property] || String(property).replace(/[A-Z]/g, (ch) => "-" + ch.toLowerCase());
}

function selectorKind(selector) {
  if (selector === "html") return { type: "root" };
  if (/^[a-z][a-z0-9]*$/.test(selector)) return { type: "tag", tag: selector };
  const named = selector.match(/^\.([_a-zA-Z][\w-]*)$/);
  if (named) return { type: "class", name: named[1] };
  return null;
}

function specificity(kind) {
  if (kind.type === "class") return 2;
  if (kind.type === "tag" || kind.type === "root") return 1;
  return 0;
}

export function classifyValue(property, raw) {
  const value = String(raw || "").trim();
  if (POLICIES.includes(value)) return { kind: "policy", policy: value, token: value };
  const length = value.match(/^(-?(?:\d+\.\d+|\d+|\.\d+))(px|em|rem|vw|%)$/);
  if (length && length[0] === value) {
    return { kind: "length", value: Number(length[1]), unit: length[2], token: value };
  }
  if (/^#[0-9a-fA-F]{6}$/.test(value)) return { kind: "color", value: value.toLowerCase(), token: value.toLowerCase() };
  if (property === "position" && ["absolute", "relative", "static"].includes(value)) {
    return { kind: "keyword", value, token: value };
  }
  return null;
}

export function parseAuthoredCss(css) {
  const rules = [];
  const diagnostics = [];
  let sheet;
  try {
    sheet = parseArchiveCss(css);
  } catch (error) {
    if (error.name !== "CssSyntaxError") throw error;
    return {rules, diagnostics: [{code: "unsupported-declaration", detail: error.reason, line: error.line, column: error.column}]};
  }
  for (const rule of sheet.nodes) {
    if (rule.type === "comment") continue;
    if (rule.type !== "rule") {
      diagnostics.push({code: "unsupported-declaration", detail: rule.type === "atrule" ? "@" + rule.name + " " + rule.params : rule.toString()});
      continue;
    }
    const declarations = [];
    for (const item of rule.nodes) {
      if (item.type === "comment") continue;
      if (item.type !== "decl" || item.important || !item.value) {
        diagnostics.push({code: "unsupported-declaration", detail: item.toString()});
        continue;
      }
      const property = item.prop.toLowerCase();
      const rawValue = item.value;
      const {line, column} = item.source.start;
      declarations.push({property, rawValue, text: property + ": " + rawValue, line, column});
    }
    for (const selector of rule.selectors) {
      const kind = selectorKind(selector);
      if (!kind) {
        diagnostics.push({code: "unsupported-declaration", detail: selector});
        continue;
      }
      for (const declaration of declarations) rules.push({selector, selectorKind: kind, ...declaration});
    }
  }
  return {rules, diagnostics};
}

function literalText(node) {
  let text = "";
  let opaque = false;
  for (const child of node.children || []) {
    if (child.kind !== "text") continue;
    for (const part of child.parts || []) {
      if (part.kind === "literal" && typeof part.value === "string") text += part.value;
      else opaque = true;
    }
  }
  return { text, opaque };
}

function literalKey(node) {
  const key = node.props?.key;
  if (!key) return { key: null, present: false };
  if (key.kind === "literal" && (typeof key.value === "string" || typeof key.value === "number")) {
    return { key: String(key.value), present: true, opaque: false };
  }
  return { key: null, present: true, opaque: true, path: key.path || null };
}

function walkElements(node, path, visit) {
  if (!node || node.kind !== "element") return;
  visit(node, path);
  let index = 0;
  for (const child of node.children || []) {
    if (child.kind === "element") {
      walkElements(child, path.concat(index), visit);
      index++;
    }
  }
}

function classTokens(node) {
  const names = [];
  for (const item of node.unresolvedStyle || []) {
    if (item.syntax === "class" && typeof item.text === "string" && item.text.trim()) names.push(...item.text.trim().split(/\s+/));
  }
  return names;
}

function modelToken(value) {
  if (!value || value.kind === "unresolved") return null;
  if (value.kind === "length" && typeof value.value === "number") {
    const unit = value.unit === "percent" ? "%" : value.unit || "";
    return String(value.value) + unit;
  }
  if (value.kind === "color" && typeof value.value === "string") return value.value.toLowerCase();
  if (value.kind === "keyword") return String(value.value);
  return null;
}

function seal(operation, values, location) {
  const extracted = registry.extract({ platform: "web", operation, values, location });
  const lowered = extracted.meaning ? registry.lower(extracted, "web") : { diagnostics: extracted.diagnostics || [] };
  return {
    meaning: extracted.meaning || null,
    operation: lowered.operation || null,
    fields: lowered.fields ? structuredClone(lowered.fields) : {},
    registryDiagnostics: [...(extracted.diagnostics || []), ...(lowered.diagnostics || [])],
  };
}

function locationOf(decl, file) {
  return { file, line: decl.line, column: decl.column, text: decl.text };
}

function addNumber(corpus, value) {
  if (typeof value === "number" && Number.isFinite(value)) corpus.numbers.add(value);
}

function addString(corpus, value) {
  if (typeof value === "string" && value) corpus.strings.add(value);
}

function remember(corpus, value) {
  if (typeof value === "number") addNumber(corpus, value);
  else if (typeof value === "string") addString(corpus, value);
  else if (Array.isArray(value)) value.forEach((item) => remember(corpus, item));
  else if (value && typeof value === "object") Object.values(value).forEach((item) => remember(corpus, item));
}

export function readContext(model, css, cssPath) {
  const diagnostics = [];
  const hash = sha256(css);
  const listed = (model?.files || []).find((file) => file.language === "css" && file.path === cssPath);
  if (!listed || listed.sha256 !== hash) {
    diagnostics.push({ code: "css-identity", detail: cssPath || "", listed: listed?.sha256 || null, actual: hash });
    return { diagnostics, facts: [], visuals: [], tagVisuals: [], corpus: { numbers: [], strings: [] }, componentId: null };
  }
  const parsed = parseAuthoredCss(css);
  diagnostics.push(...parsed.diagnostics);
  const screenId = model.screens?.[0]?.component;
  const component = (model.components || []).find((item) => item.id === screenId) || model.components?.[0];
  if (!component?.root) {
    diagnostics.push({ code: "unsupported-declaration", detail: "model has no screen component" });
    return { diagnostics, facts: [], visuals: [], tagVisuals: [], corpus: { numbers: [], strings: [] }, componentId: null };
  }
  const elements = [];
  walkElements(component.root, [], (node, path) => elements.push({ node, path }));
  const byId = new Map(elements.map((item) => [item.node.id, item]));

  for (const other of model.components || []) {
    if (other.id === component.id) continue;
    walkElements(other.root, [], (node) => {
      for (const child of node.children || []) {
        if (child.kind === "list" && child.source?.kind === "opaque") {
          diagnostics.push({
            code: "opaque-list",
            detail: "list source is opaque, so insertion identity is not in the frozen model",
            component: other.id,
            list: child.id,
            source: child.source.text || null,
            keyPath: child.key?.path || null,
          });
        }
      }
    });
  }

  const targetsOf = (rule) => {
    if (rule.selectorKind.type === "root") return [{ node: null, path: null, nodeId: null }];
    if (rule.selectorKind.type === "class") {
      return elements.filter((item) => classTokens(item.node).includes(rule.selectorKind.name));
    }
    return elements.filter((item) => item.node.tag === rule.selectorKind.tag);
  };

  const buckets = new Map();
  for (const rule of parsed.rules) {
    const targets = targetsOf(rule);
    if (!targets.length) {
      diagnostics.push({ code: "unbound-selector", detail: rule.selector, property: rule.property, text: rule.text });
      continue;
    }
    const parsedValue = classifyValue(rule.property, rule.rawValue);
    if (!parsedValue) {
      diagnostics.push({ code: "unsupported-declaration", detail: rule.text, selector: rule.selector });
      continue;
    }
    for (const target of targets) {
      const key = `${target.node?.id || "root"}\0${rule.property}`;
      const bucket = buckets.get(key) || [];
      bucket.push({ rule, parsedValue, target });
      buckets.set(key, bucket);
    }
  }

  const winners = [];
  for (const bucket of buckets.values()) {
    const best = Math.max(...bucket.map((item) => specificity(item.rule.selectorKind)));
    const top = bucket.filter((item) => specificity(item.rule.selectorKind) === best);
    const tokens = new Set(top.map((item) => norm(item.parsedValue.token)));
    if (tokens.size > 1) {
      diagnostics.push({
        code: "ambiguous-declaration",
        detail: top.map((item) => `${item.rule.selector} { ${item.rule.text} }`).join(" | "),
        property: top[0].rule.property,
        nodeId: top[0].target.node?.id || null,
      });
      continue;
    }
    winners.push(top[0]);
  }

  const absolute = new Set();
  for (const winner of winners) {
    if (winner.parsedValue.kind === "keyword" && winner.parsedValue.value === "absolute" && winner.target.node) {
      absolute.add(winner.target.node.id);
    }
  }

  const corpus = { numbers: new Set(), strings: new Set() };
  const consumeCorpus = (value) => remember(corpus, value);
  for (const winner of winners) consumeCorpus(winner.parsedValue.token);
  for (const item of elements) {
    const read = literalText(item.node);
    if (!read.opaque && read.text) consumeCorpus(read.text);
    const key = literalKey(item.node);
    if (key.key) consumeCorpus(key.key);
  }

  const facts = [];
  const visuals = [];
  const tagVisuals = [];
  const consumed = new Set();
  const fontByNode = new Map();
  const offsetByNode = new Map();

  function noteModel(node, property, token) {
    if (!node) return;
    const cssName = property;
    const hits = (node.style || []).filter((entry) => cssPropertyName(entry.property) === cssName || norm(entry.from?.text) === norm(`${property}: ${token}`));
    const textHits = (node.style || []).filter((entry) => norm(entry.from?.text) === norm(`${property}: ${token}`));
    if (textHits.length > 1) {
      diagnostics.push({
        code: "ambiguous-model-binding",
        detail: textHits.map((entry) => entry.property).join(", "),
        property,
        nodeId: node.id,
        text: textHits[0].from?.text || null,
      });
    }
    for (const entry of hits) {
      const modelTokenValue = modelToken(entry.value);
      if (modelTokenValue != null && norm(modelTokenValue) !== norm(token)) {
        diagnostics.push({
          code: "model-css-disagreement",
          detail: `${entry.property} model ${modelTokenValue} css ${token}`,
          property,
          nodeId: node.id,
        });
        return false;
      }
    }
    return true;
  }

  function pushFact(partial) {
    const sealed = seal(partial.registryOperation, partial.values, partial.location);
    diagnostics.push(...sealed.registryDiagnostics.map((item) => ({ ...item, nodeId: partial.binding?.nodeId || null })));
    if (!sealed.meaning || !sealed.operation) return;
    const fact = {
      id: `${sealed.meaning}:${partial.binding?.nodeId || "root"}:${partial.binding?.property || partial.binding?.role || sealed.operation}`,
      meaning: sealed.meaning,
      operation: sealed.operation,
      fields: sealed.fields,
      binding: partial.binding,
      origin: partial.origin || "authored",
      modelUnresolved: partial.modelUnresolved || false,
      source: partial.location,
    };
    facts.push(fact);
    consumeCorpus(fact.fields);
  }

  for (const winner of winners) {
    const { rule, parsedValue, target } = winner;
    const node = target.node;
    if (node && noteModel(node, rule.property, parsedValue.token) === false) continue;
    const binding = { nodeId: node?.id || null, path: target.path, property: rule.property };
    const location = locationOf(rule, cssPath);
    const modelEntry = node?.style?.find((entry) => norm(entry.from?.text) === norm(rule.text));
    const modelUnresolved = modelEntry?.value?.kind === "unresolved";

    if (parsedValue.kind === "policy") {
      if (!INHERITED.has(rule.property) && !["display", "margin", "width", "height", "position", "background-color", "color"].includes(rule.property)) {
        diagnostics.push({ code: "unknown-inheritedness", detail: rule.property, nodeId: node?.id || null });
      }
      const values = { property: rule.property, policy: parsedValue.policy };
      if ((parsedValue.policy === "inherit" || parsedValue.policy === "unset") && INHERITED.has(rule.property)) {
        let parent = node;
        let inherited = null;
        while (parent && !inherited) {
          const parentId = parent.id;
          const ancestor = elements.find((item) => item.node.children?.some((child) => child.id === parentId));
          parent = ancestor?.node || null;
          if (!parent) break;
          const parentDecl = winners.find((item) => item.target.node?.id === parent.id && item.rule.property === rule.property && item.parsedValue.kind !== "policy");
          if (parentDecl) inherited = parentDecl.parsedValue.token;
        }
        if (inherited == null) diagnostics.push({ code: "inherited-value-absent", detail: rule.text, nodeId: node?.id || null });
        else values.inheritedValue = inherited;
      }
      pushFact({ registryOperation: "defaulting-keyword", values, location, binding, modelUnresolved });
      consumed.add(`${node?.id || "root"}\0${rule.property}`);
      continue;
    }

    if (parsedValue.kind === "length" && ["%", "em", "rem", "vw"].includes(parsedValue.unit)) {
      const reference = NATURAL_REFERENCE[parsedValue.unit];
      pushFact({
        registryOperation: "css-length",
        values: { value: parsedValue.value, unit: parsedValue.unit, reference },
        location,
        binding,
        modelUnresolved,
      });
      consumed.add(`${node?.id || "root"}\0${rule.property}`);
      continue;
    }

    if (rule.selectorKind.type === "root" && rule.property === "font-size" && parsedValue.kind === "length" && parsedValue.unit === "px") {
      pushFact({
        registryOperation: "css-length",
        values: { value: parsedValue.value, unit: "px", reference: "root" },
        location,
        binding: { ...binding, role: "establish-root" },
        modelUnresolved: !modelEntry,
      });
      consumed.add(`root\0font-size`);
      continue;
    }

    if (node && absolute.has(node.id) && (rule.property === "left" || rule.property === "top")) {
      if (parsedValue.kind !== "length" || parsedValue.unit !== "px") {
        diagnostics.push({ code: "unsupported-declaration", detail: `offset ${rule.text}`, nodeId: node.id });
        continue;
      }
      const box = offsetByNode.get(node.id) || { x: null, y: null, location };
      if (rule.property === "left") box.x = parsedValue.value;
      if (rule.property === "top") box.y = parsedValue.value;
      offsetByNode.set(node.id, box);
      consumed.add(`${node.id}\0${rule.property}`);
      continue;
    }

    if (node && parsedValue.kind === "keyword" && rule.property === "position" && parsedValue.value === "absolute") {
      consumed.add(`${node.id}\0position`);
      continue;
    }

    if (node && (rule.property === "font-size" || rule.property === "line-height") && parsedValue.kind === "length" && !literalText(node).opaque && literalText(node).text && !["ul", "ol", "li"].includes(node.tag)) {
      const font = fontByNode.get(node.id) || { location };
      const slot = { value: parsedValue.value, unit: parsedValue.unit };
      if (rule.property === "font-size") font.size = slot;
      if (rule.property === "line-height") font.lineHeight = slot;
      fontByNode.set(node.id, font);
      consumed.add(`${node.id}\0${rule.property}`);
      continue;
    }

    const visual = { nodeId: node?.id || null, path: target.path, property: rule.property, value: parsedValue.token, tag: node?.tag || null };
    if (rule.selectorKind.type === "tag") tagVisuals.push({ tag: rule.selectorKind.tag, property: rule.property, value: parsedValue.token });
    if (node) visuals.push(visual);
    else diagnostics.push({ code: "unsupported-declaration", detail: `root visual ${rule.text}` });
  }

  for (const [nodeId, box] of offsetByNode) {
    const item = byId.get(nodeId);
    if (box.x == null || box.y == null) {
      diagnostics.push({ code: "offset-not-declared", detail: "absolute box is missing a px left or top", nodeId });
    }
    const offsets = {};
    if (box.x != null) offsets.x = box.x;
    if (box.y != null) offsets.y = box.y;
    pushFact({
      registryOperation: "position:absolute",
      values: { children: [nodeId], offsets },
      location: box.location,
      binding: { nodeId, path: item?.path || null, property: "offsets" },
    });
  }

  const listParents = new Set();
  for (const item of elements) {
    if (item.node.tag !== "ul" && item.node.tag !== "ol") continue;
    const children = (item.node.children || []).filter((child) => child.kind === "element" && child.tag === "li");
    if (!children.length) continue;
    const rows = children.map((child) => ({ child, text: literalText(child), key: literalKey(child) }));
    if (rows.some((row) => row.text.opaque || row.key.opaque || !row.key.present)) {
      diagnostics.push({ code: "ambiguous-declaration", detail: "list item text or key is not a literal", nodeId: item.node.id });
      continue;
    }
    pushFact({
      registryOperation: "ul",
      values: { items: rows.map((row) => row.text.text), keys: rows.map((row) => row.key.key) },
      location: {
        file: item.node.location?.file || cssPath,
        line: item.node.location?.line || 1,
        column: item.node.location?.column || 1,
        text: "list literals",
      },
      binding: { nodeId: item.node.id, path: item.path, property: "items" },
    });
    children.forEach((child) => listParents.add(child.id));
  }

  for (const item of elements) {
    if (listParents.has(item.node.id)) continue;
    const read = literalText(item.node);
    if (!read.text || read.opaque) continue;
    const font = fontByNode.get(item.node.id);
    const values = { text: read.text };
    if (font?.size || font?.lineHeight) {
      values.font = {};
      if (font.size) values.font.size = font.size;
      if (font.lineHeight) values.font.lineHeight = font.lineHeight;
    }
    pushFact({
      registryOperation: "text-node",
      values,
      location: font?.location || { file: item.node.location?.file || cssPath, line: item.node.location?.line || 1, column: item.node.location?.column || 1, text: read.text },
      binding: { nodeId: item.node.id, path: item.path, property: "text" },
    });
  }

  const card = parseAuthoredCss(CARD_AUTHOR_STYLE);
  for (const rule of card.rules) {
    if (rule.selectorKind.type !== "tag") continue;
    for (const item of elements) {
      if (item.node.tag !== rule.selectorKind.tag) continue;
      const owned = `${item.node.id}\0${rule.property}`;
      if (consumed.has(owned)) continue;
      const longhand = winners.some((winner) => winner.target.node?.id === item.node.id && (winner.rule.property === rule.property || winner.rule.property.startsWith(rule.property + "-")));
      if (longhand) continue;
      diagnostics.push({
        code: "card-author-conflict",
        detail: `${item.node.tag} ${rule.property} is set by the card author stylesheet and is absent from the authored css`,
        nodeId: item.node.id,
        property: rule.property,
      });
      pushFact({
        registryOperation: "defaulting-keyword",
        values: { property: rule.property, policy: "revert" },
        location: { file: "<card-author-style>", line: 1, column: 1, text: rule.text },
        binding: { nodeId: item.node.id, path: item.path, property: rule.property },
        origin: "card-author",
      });
      consumed.add(owned);
    }
  }

  return {
    diagnostics,
    facts,
    visuals,
    tagVisuals,
    corpus: { numbers: [...corpus.numbers], strings: [...corpus.strings] },
    componentId: component.id,
    cssPath,
    cssSha256: hash,
  };
}

export function unseenSource(corpus) {
  const numbers = new Set(corpus.numbers || []);
  const strings = new Set(corpus.strings || []);
  return {
    number() {
      let value = 3;
      while (numbers.has(value)) value += 1;
      numbers.add(value);
      return value;
    },
    text(prefix) {
      let value = prefix;
      let n = 2;
      while (strings.has(value)) value = `${prefix}${n++}`;
      strings.add(value);
      return value;
    },
  };
}

function clone(value) {
  return structuredClone(value);
}

export function mutateFact(fact, field, gen) {
  const next = clone(fact);
  next.id = `${fact.id}!${field}`;
  const fields = next.fields;
  if (field === "text") fields.text = gen.text("ink");
  else if (field === "font.size") fields.font.size = { value: gen.number(), unit: fields.font.size.unit };
  else if (field === "font.lineHeight") fields.font.lineHeight = { value: gen.number(), unit: fields.font.lineHeight.unit };
  else if (field === "language") fields.language = gen.text("lang");
  else if (field === "direction") fields.direction = fields.direction === "rtl" ? "ltr" : "rtl";
  else if (field === "offsets.x") fields.offsets.x = gen.number();
  else if (field === "offsets.y") fields.offsets.y = gen.number();
  else if (field === "children") fields.children = [];
  else if (field === "alignment") fields.alignment = gen.text("align");
  else if (field === "childClip") fields.childClip = gen.text("clip");
  else if (field === "items") fields.items = fields.items.map((item, index) => (index === 0 ? gen.text("item") : item));
  else if (field === "keys") fields.keys = fields.keys.map((item, index) => (index === 0 ? gen.text("key") : item));
  else if (field === "policy") fields.policy = POLICIES.find((policy) => policy !== fields.policy);
  else if (field === "inheritedValue") fields.inheritedValue = gen.text("ink");
  else if (field === "value") fields.value = gen.number();
  else if (field === "unit") fields.unit = LENGTH_UNITS.find((unit) => unit !== fields.unit);
  else if (field === "reference") fields.reference = REFERENCES.find((reference) => reference !== fields.reference);
  else throw Error("unknown field " + field);
  return next;
}

export function influenceFields(fact) {
  const fields = [];
  if (typeof fact.fields.text === "string") fields.push("text");
  if (fact.fields.font?.size) fields.push("font.size");
  if (fact.fields.font?.lineHeight) fields.push("font.lineHeight");
  if (fact.meaning === "text.run") {
    fields.push("language", "direction");
  }
  if (fact.fields.offsets) fields.push("offsets.x", "offsets.y");
  if (Array.isArray(fact.fields.children)) fields.push("children");
  if (fact.meaning === "layout.overlay") fields.push("alignment", "childClip");
  if (Array.isArray(fact.fields.items)) fields.push("items");
  if (Array.isArray(fact.fields.keys)) fields.push("keys");
  if (fact.fields.policy) fields.push("policy");
  if (Object.hasOwn(fact.fields, "inheritedValue")) fields.push("inheritedValue");
  if (typeof fact.fields.value === "number") fields.push("value");
  if (fact.fields.unit) fields.push("unit");
  if (fact.fields.reference) fields.push("reference");
  return fields;
}

export function chooseNegative(facts) {
  const authored = facts.filter((fact) => fact.origin !== "card-author" && fact.operation);
  const dropped = (fact) => fact.modelUnresolved && fact.binding?.role !== "establish-root";
  return authored.find(dropped)
    || authored.find((fact) => fact.fields.offsets)
    || authored.find((fact) => fact.modelUnresolved)
    || authored.find((fact) => typeof fact.fields.value === "number")
    || authored.find((fact) => fact.fields.policy)
    || authored.find((fact) => typeof fact.fields.text === "string")
    || authored.find((fact) => Array.isArray(fact.fields.items))
    || null;
}

export function primaryField(fact) {
  if (!fact) return null;
  if (fact.fields.offsets) return "offsets.x";
  if (typeof fact.fields.value === "number") return "value";
  if (fact.fields.policy) return "policy";
  if (typeof fact.fields.text === "string") return "text";
  if (Array.isArray(fact.fields.items)) return "items";
  return influenceFields(fact)[0] || null;
}

export function withFact(facts, replacement) {
  return facts.map((fact) => (fact.id === replacement.id.split("!")[0] ? replacement : fact));
}
