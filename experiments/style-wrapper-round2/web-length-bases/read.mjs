// Resolve the declared reference of a CSS length in the research registry.
import { createRequire } from "node:module";
import { compile } from "../../platform-style-rules/registry.mjs";
import { parseArchiveCss } from "../../wrapper-followup/web/source-sheets.mjs";

const requirePostcss = createRequire(new URL("../../wrapper-followup/web/package.json", import.meta.url));
const tokenize = requirePostcss("postcss/lib/tokenize");
const Input = requirePostcss("postcss/lib/input");
const registry = compile();

function tokensOf(text) {
  const input = new Input(String(text));
  const tokenizer = tokenize(input);
  const tokens = [];
  while (!tokenizer.endOfFile()) {
    const token = tokenizer.nextToken();
    if (!token) break;
    if (token[0] !== "space") tokens.push(token);
  }
  return tokens;
}

function dimension(word) {
  const match = /^(-?(?:\d+\.\d+|\d+|\.\d+))([a-z%]+)$/i.exec(word);
  if (!match) return null;
  return { value: Number(match[1]), unit: match[2].toLowerCase() };
}

function numberWord(word) {
  if (!/^-?(?:\d+\.\d+|\d+|\.\d+)$/.test(word)) return null;
  return Number(word);
}

// em on font-size uses the parent font. em on width uses the element's font.
// A percentage width uses the containing block width. rem uses the root font.
export function basisFor(property, unit) {
  if (unit === "em" && property === "font-size") return "parent-font";
  if (unit === "em") return "element-font";
  if (unit === "%" && (property === "width" || property === "height")) return "containing";
  if (unit === "rem") return "root";
  return null;
}

function dimensionsIn(text, property) {
  const found = [];
  for (const token of tokensOf(text)) {
    if (token[0] === "word") {
      const dim = dimension(token[1]);
      if (dim) found.push({ ...dim, reference: basisFor(property, dim.unit) });
    } else if (token[0] === "brackets") {
      found.push(...dimensionsIn(token[1].slice(1, -1), property));
    }
  }
  return found;
}

function classifyValue(property, raw) {
  const tokens = tokensOf(raw);
  if (tokens.length === 1 && tokens[0][0] === "word") {
    const dim = dimension(tokens[0][1]);
    if (dim) {
      if (dim.unit === "px") return { kind: "length", value: dim.value, unit: "px", reference: "absolute", text: raw };
      const reference = basisFor(property, dim.unit);
      if (!reference) return { kind: "diagnostic", code: "unknown-basis", property, text: raw, unit: dim.unit };
      return { kind: "length", value: dim.value, unit: dim.unit, reference, text: raw };
    }
    const number = numberWord(tokens[0][1]);
    if (number != null) return { kind: "number", value: number, text: raw };
    if (/^#[0-9a-f]{3,8}$/i.test(tokens[0][1])) return { kind: "color", value: tokens[0][1].toLowerCase(), text: raw };
    if (/^[a-z-]+$/i.test(tokens[0][1])) return { kind: "ident", value: tokens[0][1].toLowerCase(), text: raw };
  }
  if (tokens.length === 2 && tokens[0][0] === "word" && tokens[0][1].toLowerCase() === "calc" && tokens[1][0] === "brackets") {
    const parts = dimensionsIn(tokens[1][1].slice(1, -1), property);
    const references = [...new Set(parts.map((part) => part.reference))];
    if (parts.length >= 2 && references.length >= 2) {
      return { kind: "diagnostic", code: "mixed-basis", property, text: raw, parts };
    }
    return { kind: "diagnostic", code: "unknown-basis", property, text: raw, parts };
  }
  return { kind: "diagnostic", code: "unknown-basis", property, text: raw };
}

function selectorId(selector) {
  if (selector === "html" || selector === "body") return selector;
  const named = /^\.([a-z][a-z0-9-]*)$/.exec(selector);
  return named ? named[1] : null;
}

export function lowerLength(value, location) {
  const extracted = registry.extract({
    platform: "web",
    operation: "css-length",
    values: { value: value.value, unit: value.unit, reference: value.reference },
    location,
  });
  const lowered = extracted.meaning ? registry.lower(extracted, "web") : { diagnostics: extracted.diagnostics || [] };
  return {
    meaning: extracted.meaning || null,
    operation: lowered.operation || null,
    fields: lowered.fields ? { ...lowered.fields } : null,
    diagnostics: [...(extracted.diagnostics || []), ...(lowered.diagnostics || [])],
  };
}

export function parseLengthRules(css, file) {
  const diagnostics = [];
  const root = parseArchiveCss(css);
  const rules = [];
  for (const node of root.nodes || []) {
    if (node.type === "comment") continue;
    if (node.type === "atrule") {
      diagnostics.push({ code: "unsupported-rule", detail: `@${node.name}` });
      continue;
    }
    if (node.type !== "rule") {
      diagnostics.push({ code: "unsupported-rule", detail: node.type });
      continue;
    }
    const id = selectorId(node.selector);
    if (!id) {
      diagnostics.push({ code: "unsupported-selector", detail: node.selector });
      continue;
    }
    for (const child of node.nodes || []) {
      if (child.type === "comment") continue;
      if (child.type !== "decl") {
        diagnostics.push({ code: "unsupported-rule", detail: child.type, selector: node.selector });
        continue;
      }
      const property = child.prop.toLowerCase();
      const classified = classifyValue(property, child.value.trim());
      rules.push({
        id,
        property,
        classified,
        location: {
          file,
          line: child.source?.start?.line || 1,
          column: child.source?.start?.column || 1,
          text: `${property}: ${child.value.trim()}`,
        },
      });
    }
  }

  return { rules, diagnostics };
}

export function usedLength(fields, context, property = "width") {
  if (!fields || typeof fields.value !== "number" || !fields.reference) return null;
  let basis;
  switch (fields.reference) {
    case "element-font": basis = context.childFontPx; break;
    case "parent-font": basis = context.parentFontPx; break;
    case "root": basis = context.rootFontPx; break;
    case "containing": {
      const dimension = property === "width" ? context.parentWidthPx : property === "height" ? context.parentHeightPx : undefined;
      return Number.isFinite(dimension) ? fields.value * dimension / 100 : null;
    }
    default: return null;
  }
  return Number.isFinite(basis) ? fields.value * basis : null;
}

export function appliedDeclaration(fields) {
  if (!fields || typeof fields.value !== "number" || !fields.unit) return null;
  return fields.unit === "%" ? `${fields.value}%` : `${fields.value}${fields.unit}`;
}
