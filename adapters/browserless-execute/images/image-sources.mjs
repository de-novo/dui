// Selecting the image candidate: srcset, sizes and media conditions.
import { height, width } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';

function asciiWhitespace(character) {
  return character === ' ' || character === '\t' || character === '\n' || character === '\f' || character === '\r';
}
function parseSrcsetAttribute(input) {
  const candidates = [];
  let position = 0;
  const atEnd = () => position >= input.length;
  const current = () => input[position];
  while (true) {
    while (!atEnd() && (asciiWhitespace(current()) || current() === ',')) position += 1;
    if (atEnd()) return candidates;
    let url = '';
    while (!atEnd() && !asciiWhitespace(current())) {
      url += current();
      position += 1;
    }
    const descriptors = [];
    if (url.endsWith(',')) {
      url = url.replace(/,+$/, '');
    } else {
      while (!atEnd() && asciiWhitespace(current())) position += 1;
      let descriptor = '';
      let mode = 'in-descriptor';
      let done = false;
      while (!done) {
        const eof = atEnd();
        const character = eof ? null : current();
        if (mode === 'in-descriptor') {
          if (!eof && asciiWhitespace(character)) {
            if (descriptor) {
              descriptors.push(descriptor);
              descriptor = '';
            }
            mode = 'after-descriptor';
            position += 1;
          } else if (character === ',') {
            position += 1;
            if (descriptor) descriptors.push(descriptor);
            done = true;
          } else if (character === '(') {
            descriptor += character;
            mode = 'in-parens';
            position += 1;
          } else if (eof) {
            if (descriptor) descriptors.push(descriptor);
            done = true;
          } else {
            descriptor += character;
            position += 1;
          }
        } else if (mode === 'in-parens') {
          if (character === ')') {
            descriptor += character;
            mode = 'in-descriptor';
            position += 1;
          } else if (eof) {
            descriptors.push(descriptor);
            done = true;
          } else {
            descriptor += character;
            position += 1;
          }
        } else if (!eof && asciiWhitespace(character)) {
          position += 1;
        } else if (eof) {
          done = true;
        } else {
          mode = 'in-descriptor';
        }
      }
    }
    let error = false;
    let width = null;
    let density = null;
    let futureHeight = null;
    for (const item of descriptors) {
      const widthMatch = /^([0-9]+)w$/.exec(item);
      const densityMatch = /^(-?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)x$/.exec(item);
      const heightMatch = /^([0-9]+)h$/.exec(item);
      if (widthMatch) {
        if (width !== null || density !== null) error = true;
        width = Number(widthMatch[1]);
        if (width === 0) error = true;
      } else if (densityMatch) {
        if (width !== null || density !== null || futureHeight !== null) error = true;
        density = Number(densityMatch[1]);
        if (density < 0) error = true;
      } else if (heightMatch) {
        if (futureHeight !== null || density !== null) error = true;
        futureHeight = Number(heightMatch[1]);
        if (futureHeight === 0) error = true;
      } else {
        error = true;
      }
    }
    if (futureHeight !== null && width === null) error = true;
    if (!error) candidates.push({ url, width, density });
  }
}
function splitCssCommaList(input) {
  const parts = [];
  let depth = 0;
  let quote = null;
  let escaped = false;
  let start = 0;
  for (let index = 0; index < input.length; index += 1) {
    const character = input[index];
    if (quote) {
      if (escaped) escaped = false;
      else if (character === '\\') escaped = true;
      else if (character === quote) quote = null;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
    } else if (character === '(') {
      depth += 1;
    } else if (character === ')') {
      depth = Math.max(0, depth - 1);
    } else if (character === ',' && depth === 0) {
      parts.push(input.slice(start, index));
      start = index + 1;
    }
  }
  parts.push(input.slice(start));
  return parts;
}
function finalCssComponent(input) {
  let depth = 0;
  let quote = null;
  let escaped = false;
  let start = null;
  let finalStart = null;
  for (let index = 0; index < input.length; index += 1) {
    const character = input[index];
    if (quote) {
      if (escaped) escaped = false;
      else if (character === '\\') escaped = true;
      else if (character === quote) quote = null;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
    } else if (character === '(') {
      depth += 1;
    } else if (character === ')') {
      depth = Math.max(0, depth - 1);
    }
    if (depth === 0 && asciiWhitespace(character)) {
      start = null;
    } else if (start === null) {
      start = index;
      finalStart = index;
    }
  }
  if (finalStart === null) return null;
  return { value: input.slice(finalStart).trim(), media: input.slice(0, finalStart).trim() };
}
const cssLengthUnits = new Set([
  'px', 'cm', 'mm', 'q', 'in', 'pt', 'pc',
  'cap', 'ch', 'em', 'ex', 'ic', 'lh', 'rem', 'rlh',
  'vw', 'vh', 'vi', 'vb', 'vmin', 'vmax',
  'svw', 'svh', 'svi', 'svb', 'svmin', 'svmax',
  'lvw', 'lvh', 'lvi', 'lvb', 'lvmin', 'lvmax',
  'dvw', 'dvh', 'dvi', 'dvb', 'dvmin', 'dvmax',
  'cqw', 'cqh', 'cqi', 'cqb', 'cqmin', 'cqmax',
]);
function resolveSimpleLength(text) {
  const match = /^([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)([a-zA-Z]+)?$/.exec(text.trim());
  if (!match) {
    return /^(?:calc|min|max|clamp|round|mod|rem)\([\s\S]*\)$/i.test(text.trim())
      ? { status: 'unknown' }
      : { status: 'invalid' };
  }
  const value = Number(match[1]);
  const unit = (match[2] ?? '').toLowerCase();
  if (!Number.isFinite(value) || value < 0) return { status: 'invalid' };
  if (!unit) return value === 0 ? { status: 'known', value: 0 } : { status: 'invalid' };
  if (!cssLengthUnits.has(unit)) return { status: 'invalid' };
  const absolute = {
    px: 1,
    in: 96,
    cm: 96 / 2.54,
    mm: 96 / 25.4,
    q: 96 / 101.6,
    pt: 96 / 72,
    pc: 16,
  }[unit];
  if (absolute) return { status: 'known', value: value * absolute };
  if (unit === 'vw') return { status: 'known', value: value * width / 100 };
  if (unit === 'vh') return { status: 'known', value: value * height / 100 };
  if (unit === 'vmin') return { status: 'known', value: value * Math.min(width, height) / 100 };
  if (unit === 'vmax') return { status: 'known', value: value * Math.max(width, height) / 100 };
  return { status: 'unknown' };
}
function evaluateSimpleMediaCondition(condition) {
  let text = condition.trim();
  let negate = false;
  const notMatch = /^not\b/i.exec(text);
  if (notMatch) {
    negate = true;
    text = text.slice(notMatch[0].length).trimStart();
  }
  if (/\bor\b/i.test(text)) return null;
  let position = 0;
  let result = true;
  while (position < text.length) {
    const rest = text.slice(position);
    const feature = /^\(\s*((?:min-|max-)?(?:device-)?(?:width|height))\s*:\s*([^()]+?)\s*\)/i.exec(rest);
    if (!feature) return null;
    const length = resolveSimpleLength(feature[2]);
    if (length.status !== 'known') return null;
    const name = feature[1].toLowerCase();
    const actual = name.endsWith('width') ? width : height;
    const expected = length.value;
    const matches = name.startsWith('min-') ? actual >= expected : name.startsWith('max-') ? actual <= expected : actual === expected;
    result &&= matches;
    position += feature[0].length;
    while (position < text.length && asciiWhitespace(text[position])) position += 1;
    if (position >= text.length) break;
    const andMatch = /^and\b/i.exec(text.slice(position));
    if (!andMatch) return null;
    position += andMatch[0].length;
    while (position < text.length && asciiWhitespace(text[position])) position += 1;
  }
  return negate ? !result : result;
}
function parseSizesForImageSource(sizes, element) {
  if (sizes === '') return { status: 'known', value: width };
  const entries = splitCssCommaList(sizes.replace(/\/\*[\s\S]*?\*\//g, ' '));
  for (const [index, rawEntry] of entries.entries()) {
    const entry = rawEntry.trim();
    if (!entry) continue;
    if (/^auto$/i.test(entry)) {
      if (index === 0 && !element.isConnected) continue;
      return { status: 'unknown' };
    }
    const final = finalCssComponent(entry);
    if (!final) continue;
    const length = resolveSimpleLength(final.value);
    if (length.status === 'invalid') continue;
    if (!final.media) return length.status === 'known' ? length : { status: 'unknown' };
    const mediaMatches = evaluateSimpleMediaCondition(final.media);
    if (mediaMatches === null) return { status: 'unknown' };
    if (!mediaMatches) continue;
    return length.status === 'known' ? length : { status: 'unknown' };
  }
  return { status: 'known', value: width };
}
export function selectImageSource(element, state) {
  const parent = element.parentElement;
  if (parent?.localName === 'picture') {
    for (const child of parent.children) {
      if (child === element) break;
      if (child.localName === 'source' && child.hasAttribute('srcset')) return { status: 'unknown' };
    }
  }
  const parsed = state.srcset === '' ? [] : parseSrcsetAttribute(state.srcset);
  const candidates = parsed.map((candidate) => ({ ...candidate }));
  const hasDensityOne = candidates.some((candidate) => candidate.density === 1);
  const hasWidthDescriptor = candidates.some((candidate) => candidate.width !== null);
  if (state.src !== '' && !hasDensityOne && !hasWidthDescriptor) candidates.push({ url: state.src, width: null, density: null });
  let sourceSize = null;
  if (hasWidthDescriptor) {
    // The width of a frame is that of its element, which no layout has settled yet.
    if (state.view !== window) return { status: 'unknown' };
    const parsedSize = parseSizesForImageSource(state.sizes, element);
    if (parsedSize.status !== 'known') return { status: 'unknown' };
    sourceSize = parsedSize.value;
  }
  const normalized = candidates.map((candidate) => ({
    url: candidate.url,
    density: candidate.density ?? (candidate.width === null ? 1 : candidate.width / sourceSize),
  }));
  if (!normalized.length) return { status: 'missing' };
  const unique = [];
  for (const candidate of normalized) {
    if (!unique.some((existing) => existing.density === candidate.density)) unique.push(candidate);
  }
  unique.sort((a, b) => a.density - b.density);
  const devicePixelRatio = Number.isFinite(window.devicePixelRatio) && window.devicePixelRatio > 0 ? window.devicePixelRatio : 1;
  const selected = unique.find((candidate) => candidate.density >= devicePixelRatio) ?? unique[unique.length - 1];
  return { status: 'selected', url: selected.url, density: selected.density };
}
