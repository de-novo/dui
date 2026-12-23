// Font face descriptors and the font shorthand, parsed by the DOM engine's CSS grammar.
import cssParseContext from 'jsdom/lib/jsdom/living/css/parse/context.js';
import cssParser from 'jsdom/lib/jsdom/living/css/parse/parser.js';
import cssSerialize from 'jsdom/lib/jsdom/living/css/serialize.js';
import cssValues from 'jsdom/lib/jsdom/living/css/values/value.js';
import { parseUrangeList } from '../font-urange.mjs';
import { window } from '../host/sandbox.mjs';

export const FONT_FACE_MAX_SOURCES = 16;
let fontParseContext = null;

export function fontDomException(message, name) {
  return new window.DOMException(message, name);
}
export function fontSyntaxError(message) {
  return fontDomException(message, 'SyntaxError');
}

function fontCssContext() {
  if (!fontParseContext) fontParseContext = cssParseContext.createVirtualContext(window, '@font-face');
  return fontParseContext;
}
function parseFontGrammar(input, grammar) {
  try {
    const parsed = cssParser.parseGrammar(String(input), grammar, fontCssContext());
    return parsed && !cssValues.isFailure(parsed) ? parsed : null;
  } catch {
    return null;
  }
}
function serializedCssValue(parsed, fallback) {
  try {
    const serialized = cssSerialize.serializeComponentValue(parsed);
    if (typeof serialized === 'string' && serialized.trim()) return serialized;
  } catch { /* jsdom's internal AST is heterogeneous; validation already succeeded */ }
  return String(fallback).trim().replace(/[\t\n\f\r ]+/g, ' ');
}
function cssAtomicText(node) {
  if (!node || typeof node !== 'object') return null;
  if (typeof node.value === 'string') return node.value;
  if (typeof node.value === 'number') return String(node.value);
  return null;
}
function cssFamilyName(node) {
  if (!node || typeof node !== 'object') return null;
  if (Array.isArray(node)) {
    const parts = node.map(cssFamilyName).filter((part) => part !== null && part !== '');
    if (!parts.length) return null;
    return parts.join(node.separator === ',' ? ', ' : ' ');
  }
  if (node.name === 'url') return null;
  return cssAtomicText(node);
}
export function cssParseFamilyName(input) {
  const parsed = parseFontGrammar(input, '<font-family-name>');
  const family = parsed && cssFamilyName(parsed);
  if (!family) throw fontSyntaxError(`FontFace family ${String(input)} is not a valid <font-family-name>`);
  return family;
}
export function cssParseUnicodeRanges(input) {
  const parsed = parseUrangeList(input);
  if (!parsed) throw fontSyntaxError(`unicodeRange ${String(input)} is not a valid <urange>#`);
  return parsed;
}
export function parseFontDescriptorValue(name, input) {
  const grammars = {
    style: 'auto | normal | italic | left | right | oblique [ <angle [-90deg,90deg]>{1,2} ]?',
    weight: '<font-weight-absolute>{1,2} | auto',
    width: "auto | <'font-width'>{1,2}",
    variant: 'normal | small-caps',
    featureSettings: 'normal | <feature-tag-value>#',
    variationSettings: 'normal | [ <string> <number> ]#',
    display: 'auto | block | swap | fallback | optional',
    ascentOverride: '[ normal | <percentage [0,∞]> ]{1,2}',
    descentOverride: '[ normal | <percentage [0,∞]> ]{1,2}',
    lineGapOverride: '[ normal | <percentage [0,∞]> ]{1,2}',
    sizeAdjust: '<percentage [0,∞]>',
  };
  const grammar = grammars[name];
  if (!grammar) throw fontSyntaxError(`FontFace descriptor ${name} is unsupported`);
  const parsed = parseFontGrammar(input, grammar);
  if (!parsed) throw fontSyntaxError(`FontFace descriptor ${name} value ${String(input)} is invalid`);
  return serializedCssValue(parsed, input);
}
function numericPair(text, keywords) {
  const parts = String(text).trim().split(/\s+/).filter(Boolean);
  if (parts.length === 1 && Object.hasOwn(keywords, parts[0].toLowerCase())) {
    const value = keywords[parts[0].toLowerCase()];
    return [value, value];
  }
  const values = [];
  for (const part of parts.slice(0, 2)) {
    const match = /^(-?(?:\d+(?:\.\d+)?|\.\d+))%?$/.exec(part);
    if (!match) return null;
    values.push(Number(match[1]));
  }
  if (!values.length) return null;
  if (values.length === 1) values.push(values[0]);
  return [Math.min(values[0], values[1]), Math.max(values[0], values[1])];
}
export function fontWeightRange(text) {
  return numericPair(text, { normal: 400, bold: 700, auto: 400 }) ?? [400, 400];
}
export function fontWidthRange(text) {
  return numericPair(text, {
    normal: 100,
    auto: 100,
    'ultra-condensed': 50,
    'extra-condensed': 62.5,
    condensed: 75,
    'semi-condensed': 87.5,
    'semi-expanded': 112.5,
    expanded: 125,
    'extra-expanded': 150,
    'ultra-expanded': 200,
  }) ?? [100, 100];
}
export function fontStyleCapabilities(text) {
  const normalized = String(text).trim().toLowerCase();
  if (normalized === 'italic') return { italic: [1, 1], oblique: null };
  if (normalized.startsWith('oblique')) {
    const angles = [...normalized.matchAll(/(-?(?:\d+(?:\.\d+)?|\.\d+))deg/g)].map((match) => Number(match[1]));
    if (!angles.length) angles.push(20);
    if (angles.length === 1) angles.push(angles[0]);
    return { italic: null, oblique: [Math.min(angles[0], angles[1]), Math.max(angles[0], angles[1])] };
  }
  return { italic: [0, 0], oblique: [0, 0] };
}

export function fontCaseless(family) {
  // CSS localized family matching is Unicode default caseless matching without
  // normalization or language tailoring. ECMAScript has no full casefold
  // operation; per-code-point lowercase is the closest deterministic primitive
  // and intentionally does not normalize compatibility sequences.
  return Array.from(family).map((character) => character.toLowerCase()).join('');
}
export function parseFontSrcList(input) {
  const parsed = parseFontGrammar(input, '<font-src-list>');
  if (!parsed) throw fontSyntaxError('FontFace source is not a valid <font-src-list>');
  const entries = Array.isArray(parsed) ? parsed : [parsed];
  const meaningful = (node) => node && typeof node === 'object' &&
    (Array.isArray(node) || node.name !== undefined || node.value !== undefined);
  const functionValue = (node) => {
    if (!node || typeof node !== 'object') return null;
    if (typeof node.value?.value === 'string') return node.value.value;
    if (typeof node.value === 'string') return node.value;
    if (Array.isArray(node.value)) {
      const values = node.value.map((part) => cssAtomicText(part) ?? cssFamilyName(part)).filter(Boolean);
      return values.length ? values.join(' ') : null;
    }
    return cssAtomicText(node.value) ?? cssFamilyName(node.value);
  };
  const out = [];
  for (const entry of entries) {
    if (!meaningful(entry) || out.length >= FONT_FACE_MAX_SOURCES) continue;
    if (!Array.isArray(entry) && entry.name === 'local') {
      const family = cssFamilyName(entry.value) ?? functionValue(entry);
      if (family) out.push({ kind: 'local', family });
      continue;
    }
    const parts = (Array.isArray(entry) ? entry : [entry]).filter(meaningful);
    const urlNode = parts.find((part) => part?.types?.includes('<url>') || part?.name === 'url');
    if (!urlNode) continue;
    const raw = typeof urlNode.value === 'string'
      ? urlNode.value
      : Array.isArray(urlNode.value) && typeof urlNode.value[0]?.value === 'string'
        ? urlNode.value[0].value
        : null;
    if (raw === null) continue;
    let format = null;
    const tech = [];
    for (const part of parts) {
      if (part === urlNode) continue;
      if (part?.name === 'format') {
        const value = functionValue(part);
        if (value) format = value;
      } else if (part?.name === 'tech') {
        const values = Array.isArray(part.value) ? part.value : [part.value];
        for (const item of values) {
          const value = cssAtomicText(item) ?? cssFamilyName(item);
          if (value) tech.push(value);
        }
      }
    }
    out.push({ kind: 'url', url: raw, ...(format ? { format } : {}), ...(tech.length ? { tech } : {}) });
  }
  if (!out.length) throw fontSyntaxError('FontFace source contains no usable local() or url() source');
  return out;
}

function parseFontWeightRequest(value) {
  const numeric = Number(value);
  if (Number.isFinite(numeric)) return Math.min(1000, Math.max(1, numeric));
  return String(value).toLowerCase() === 'bold' ? 700 : 400;
}
function fontWidthKeywordValue(value) {
  return fontWidthRange(String(value))[0];
}
export function parseFontShorthand(input) {
  const text = String(input);
  if (/^(?:inherit|initial|revert(?:-layer)?|unset)$/i.test(text.trim())) {
    throw fontSyntaxError('CSS-wide keywords are not valid in FontFaceSet font matching input');
  }
  let parsed;
  try {
    parsed = cssParser.parseDestructuredDeclaration('font', text, false, window.document.body ?? window.document.documentElement ?? window);
  } catch {
    parsed = null;
  }
  if (!parsed || cssValues.isFailure(parsed) || !Array.isArray(parsed.value)) {
    throw fontSyntaxError(`${text} is not a valid CSS font shorthand`);
  }
  const [settings, , , families] = parsed.value;
  if (!Array.isArray(families)) return { system: true, families: [], style: 'normal', weight: 400, width: 100 };
  const familyList = [];
  for (const familyNode of Array.isArray(families) ? families : [families]) {
    if (!familyNode || (typeof familyNode === 'object' && !Array.isArray(familyNode) && familyNode.value === undefined && !familyNode.types?.length)) continue;
    const family = cssFamilyName(familyNode);
    if (family) familyList.push(family);
  }
  if (!familyList.length) throw fontSyntaxError(`${text} does not contain a font family`);
  const values = { style: 'normal', variant: 'normal', weight: 'normal', width: 'normal' };
  if (Array.isArray(settings)) {
    for (const part of settings.slice(0, 4)) {
      const types = part?.types ?? [];
      const value = cssAtomicText(part) ?? cssFamilyName(part);
      if (!value) continue;
      if (types.includes("<'font-style'>")) values.style = value;
      else if (types.includes('<font-variant-css2>')) values.variant = value;
      else if (types.includes("<'font-weight'>") || types.includes('<font-weight-absolute>')) values.weight = value;
      else if (types.includes('<font-width-css3>') || types.includes("<'font-width'>")) values.width = value;
    }
  }
  return {
    system: false,
    families: familyList,
    style: values.style,
    weight: parseFontWeightRequest(values.weight),
    width: fontWidthKeywordValue(values.width),
  };
}
