import cssParseContext from "jsdom/lib/jsdom/living/css/parse/context.js";
import cssParser from "jsdom/lib/jsdom/living/css/parse/parser.js";
import cssSerialize from "jsdom/lib/jsdom/living/css/serialize.js";
import cssValues from "jsdom/lib/jsdom/living/css/values/value.js";
import { readRange } from "./font-handles.mts";
import { window } from "../host/sandbox.mjs";

import { rules, putUnits, fontGrammars } from "../worker-rules.mts";
export const FONT_FACE_MAX_SOURCES = rules.dui_font_sources();
export type Source =
  | { kind: "local"; family: string }
  | { kind: "url"; url: string; format?: string; tech?: string[] };
let fontParseContext: unknown = null;

export function fontDomException(message: string, name: string) {
  return new window.DOMException(message, name);
}
export function fontSyntaxError(message: string) {
  return fontDomException(message, "SyntaxError");
}

function fontCssContext() {
  if (!fontParseContext)
    fontParseContext = cssParseContext.createVirtualContext(window, "@font-face");
  return fontParseContext;
}
function parseFontGrammar(input: unknown, grammar: string) {
  try {
    const parsed = cssParser.parseGrammar(String(input), grammar, fontCssContext());
    return parsed && !cssValues.isFailure(parsed) ? parsed : null;
  } catch {
    return null;
  }
}
function serializedCssValue(parsed: unknown, fallback: unknown) {
  try {
    const serialized = cssSerialize.serializeComponentValue(parsed);
    if (typeof serialized === "string" && serialized.trim()) return serialized;
  } catch {
    /* jsdom's internal AST is heterogeneous; validation already succeeded */
  }
  return String(fallback)
    .trim()
    .replace(/[\t\n\f\r ]+/g, " ");
}
function cssAtomicText(node: unknown) {
  if (!node || typeof node !== "object") return null;
  if (!("value" in node)) return null;
  if (typeof node.value === "string") return node.value;
  if (typeof node.value === "number") return String(node.value);
  return null;
}
function cssFamilyName(node: unknown): string | null {
  if (!node || typeof node !== "object") return null;
  if (Array.isArray(node)) {
    const parts = node.map(cssFamilyName).filter((part) => part !== null && part !== "");
    if (!parts.length) return null;
    return parts.join("separator" in node && node.separator === "," ? ", " : " ");
  }
  if ("name" in node && node.name === "url") return null;
  return cssAtomicText(node);
}
export function cssParseFamilyName(input: unknown) {
  const parsed = parseFontGrammar(input, "<font-family-name>");
  const family = parsed && cssFamilyName(parsed);
  if (!family)
    throw fontSyntaxError(`FontFace family ${String(input)} is not a valid <font-family-name>`);
  return family;
}
export function cssParseUnicodeRanges(input: unknown) {
  const parsed = readRange(String(input));
  if (!parsed) throw fontSyntaxError(`unicodeRange ${String(input)} is not a valid <urange>#`);
  return parsed;
}
export function parseFontDescriptorValue(name: string, input: unknown) {
  const grammar = fontGrammars[name as keyof typeof fontGrammars];
  if (!grammar) throw fontSyntaxError(`FontFace descriptor ${name} is unsupported`);
  const parsed = parseFontGrammar(input, grammar);
  if (!parsed)
    throw fontSyntaxError(`FontFace descriptor ${name} value ${String(input)} is invalid`);
  return serializedCssValue(parsed, input);
}
export function parseFontSrcList(input: unknown) {
  const parsed = parseFontGrammar(input, "<font-src-list>");
  if (!parsed) throw fontSyntaxError("FontFace source is not a valid <font-src-list>");
  const entries = Array.isArray(parsed) ? parsed : [parsed];
  const meaningful = (node: CssPart) =>
    node &&
    typeof node === "object" &&
    (Array.isArray(node) || node.name !== undefined || node.value !== undefined);
  const functionValue = (node: CssPart) => {
    if (!node || typeof node !== "object") return null;
    if (
      typeof node.value === "object" &&
      !Array.isArray(node.value) &&
      typeof node.value?.value === "string"
    )
      return node.value.value;
    if (!("value" in node)) return null;
    if (typeof node.value === "string") return node.value;
    if (Array.isArray(node.value)) {
      const values = node.value
        .map((part) => cssAtomicText(part) ?? cssFamilyName(part))
        .filter(Boolean);
      return values.length ? values.join(" ") : null;
    }
    return cssAtomicText(node.value) ?? cssFamilyName(node.value);
  };
  const out: Source[] = [];
  for (const entry of entries) {
    if (!meaningful(entry) || out.length >= FONT_FACE_MAX_SOURCES) continue;
    if (!Array.isArray(entry) && entry.name === "local") {
      const family = cssFamilyName(entry.value) ?? functionValue(entry);
      if (family) out.push({ kind: "local", family });
      continue;
    }
    const parts = (Array.isArray(entry) ? entry : [entry]).filter(meaningful);
    const urlNode = parts.find((part) => part?.types?.includes("<url>") || part?.name === "url");
    if (!urlNode) continue;
    const raw =
      typeof urlNode.value === "string"
        ? urlNode.value
        : Array.isArray(urlNode.value) && typeof urlNode.value[0]?.value === "string"
          ? urlNode.value[0].value
          : null;
    if (raw === null) continue;
    let format = null;
    const tech = [];
    for (const part of parts) {
      if (part === urlNode) continue;
      if (part?.name === "format") {
        const value = functionValue(part);
        if (value) format = value;
      } else if (part?.name === "tech") {
        const values = Array.isArray(part.value) ? part.value : [part.value];
        for (const item of values) {
          const value = cssAtomicText(item) ?? cssFamilyName(item);
          if (value) tech.push(value);
        }
      }
    }
    out.push({
      kind: "url",
      url: raw,
      ...(format ? { format } : {}),
      ...(tech.length ? { tech } : {}),
    });
  }
  if (!out.length)
    throw fontSyntaxError("FontFace source contains no usable local() or url() source");
  return out;
}

export function parseFontShorthand(input: unknown) {
  const text = String(input);
  putUnits(text.trim());
  if (rules.dui_font_keyword()) {
    throw fontSyntaxError("CSS-wide keywords are not valid in FontFaceSet font matching input");
  }
  let parsed;
  try {
    parsed = cssParser.parseDestructuredDeclaration(
      "font",
      text,
      false,
      window.document.body ?? window.document.documentElement ?? window,
    );
  } catch {
    parsed = null;
  }
  if (!parsed || cssValues.isFailure(parsed) || !Array.isArray(parsed.value)) {
    throw fontSyntaxError(`${text} is not a valid CSS font shorthand`);
  }
  const [settings, , , families] = parsed.value as (CssPart | CssPart[])[];
  if (!Array.isArray(families))
    return { system: true, families: [], style: "normal", weight: "normal", width: "normal" };
  const familyList = [];
  for (const familyNode of Array.isArray(families) ? families : [families]) {
    if (
      !familyNode ||
      (typeof familyNode === "object" &&
        !Array.isArray(familyNode) &&
        familyNode.value === undefined &&
        !familyNode.types?.length)
    )
      continue;
    const family = cssFamilyName(familyNode);
    if (family) familyList.push(family);
  }
  if (!familyList.length) throw fontSyntaxError(`${text} does not contain a font family`);
  const values = { style: "normal", variant: "normal", weight: "normal", width: "normal" };
  if (Array.isArray(settings)) {
    for (const part of settings.slice(0, 4)) {
      const types = part?.types ?? [];
      const value = cssAtomicText(part) ?? cssFamilyName(part);
      if (!value) continue;
      if (types.includes("<'font-style'>")) values.style = serializedCssValue(part, value);
      else if (types.includes("<font-variant-css2>")) values.variant = value;
      else if (types.includes("<'font-weight'>") || types.includes("<font-weight-absolute>"))
        values.weight = value;
      else if (types.includes("<font-width-css3>") || types.includes("<'font-width'>"))
        values.width = value;
    }
  }
  return {
    system: false,
    families: familyList,
    style: values.style,
    weight: values.weight,
    width: values.width,
  };
}
