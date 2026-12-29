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
    if (out.length >= FONT_FACE_MAX_SOURCES) break;
    const parts: CssPart[] = (Array.isArray(entry) ? entry : [entry]).filter(meaningful);
    const strings: string[] = [];
    const handle = (value: string | null) => (value === null ? 0 : strings.push(value));
    let names = "";
    const fields: number[] = [];
    for (const part of parts) {
      const name = part.name ?? "";
      names += name;
      const raw =
        typeof part.value === "string"
          ? part.value
          : Array.isArray(part.value) && typeof part.value[0]?.value === "string"
            ? part.value[0].value
            : null;
      const family = name === "local" ? (cssFamilyName(part.value) ?? functionValue(part)) : null;
      const text = name === "format" ? functionValue(part) : null;
      const items = name === "tech" ? (Array.isArray(part.value) ? part.value : [part.value]) : [];
      fields.push(
        name.length,
        Number(!!part.types?.includes("<url>")),
        handle(raw),
        handle(family || null),
        handle(text || null),
        items.length,
      );
      for (const item of items)
        fields.push(handle((cssAtomicText(item) ?? cssFamilyName(item)) || null));
    }
    putUnits(names);
    const address = rules.dui_font_fields(fields.length);
    if (!address) throw new RangeError("Font source buffer unavailable");
    new Uint32Array(rules.memory.buffer, address, fields.length).set(fields);
    const count = rules.dui_font_source(!Array.isArray(entry), out.length);
    if (!count) continue;
    const indexes = rules.dui_font_indexes();
    const [first, format, ...tech] = Array.from(
      new Uint32Array(rules.memory.buffer, indexes, count),
      (i) => strings[i - 1],
    );
    if (count === 1) out.push({ kind: "local", family: first });
    else
      out.push({
        kind: "url",
        url: first,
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
  const values = { style: "normal", weight: "normal", width: "normal" };
  if (Array.isArray(settings)) {
    for (const part of settings.slice(0, 4)) {
      const types = part?.types ?? [];
      const value = cssAtomicText(part) ?? cssFamilyName(part);
      if (!value) continue;
      putUnits(types.join("\0"));
      const slot = rules.dui_font_setting();
      if (slot === 1) values.style = serializedCssValue(part, value);
      if (slot === 2) values.weight = value;
      if (slot === 3) values.width = value;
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
