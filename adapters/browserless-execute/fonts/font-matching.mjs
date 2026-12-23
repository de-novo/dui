// Font matching: which faces a font request selects for a text.
import { fontCaseless, parseFontShorthand } from './font-descriptors.mjs';
import { fontFaceInternals } from './font-face-state.mjs';

function directionalRangeRank(range, desired, belowFirst) {
  if (desired >= range[0] && desired <= range[1]) return [0, 0];
  const below = range[1] < desired ? desired - range[1] : null;
  const above = range[0] > desired ? range[0] - desired : null;
  if (below !== null) return belowFirst ? [1, below] : [2, below];
  return belowFirst ? [2, above ?? 0] : [1, above ?? 0];
}
function fontWeightRank(range, desired) {
  if (desired >= range[0] && desired <= range[1]) return [0, 0];
  if (desired >= 400 && desired <= 500) {
    if (range[0] > desired && range[0] <= 500) return [1, range[0] - desired];
    if (range[1] < desired) return [2, desired - range[1]];
    return [3, Math.max(0, range[0] - desired)];
  }
  return directionalRangeRank(range, desired, desired < 400 ? true : false);
}
function positiveRangeDistance(range, threshold = 0) {
  if (!range || range[1] <= threshold) return Infinity;
  return Math.max(range[0] - threshold, 0);
}
function negativeRangeDistance(range, threshold = 0) {
  if (!range || range[0] >= threshold) return Infinity;
  return Math.abs(Math.min(range[1], threshold) - threshold);
}
function fontStyleRank(capabilities, request) {
  const styleText = String(request.style ?? 'normal').toLowerCase();
  if (styleText === 'italic') {
    if (capabilities.italic && capabilities.italic[0] <= 1 && capabilities.italic[1] >= 1) return [0, 0];
    const positiveItalic = positiveRangeDistance(capabilities.italic, 0);
    if (Number.isFinite(positiveItalic)) return [1, positiveItalic];
    const highOblique = capabilities.oblique && capabilities.oblique[1] >= 11
      ? Math.max(0, capabilities.oblique[0] - 11) : Infinity;
    if (Number.isFinite(highOblique)) return [2, highOblique];
    const positiveOblique = positiveRangeDistance(capabilities.oblique, 0);
    if (Number.isFinite(positiveOblique)) return [3, positiveOblique];
    const negativeItalic = negativeRangeDistance(capabilities.italic, 0) || (capabilities.italic?.[1] === 0 ? 0 : Infinity);
    if (Number.isFinite(negativeItalic)) return [4, negativeItalic];
    const negativeOblique = negativeRangeDistance(capabilities.oblique, 0) || (capabilities.oblique?.[1] === 0 ? 0 : Infinity);
    return [5, Number.isFinite(negativeOblique) ? negativeOblique : 0];
  }
  if (styleText.startsWith('oblique')) {
    const angleMatch = /(-?(?:\d+(?:\.\d+)?|\.\d+))deg/.exec(styleText);
    const sign = angleMatch && Number(angleMatch[1]) < 0 ? -1 : 1;
    const angle = Math.abs(angleMatch ? Number(angleMatch[1]) : 20);
    const range = sign > 0 ? capabilities.oblique : capabilities.oblique && [-capabilities.oblique[1], -capabilities.oblique[0]];
    if (range && range[0] <= angle && range[1] >= angle) return [0, 0];
    const positiveOblique = positiveRangeDistance(range, 0);
    if (Number.isFinite(positiveOblique)) return [1, positiveOblique];
    const positiveItalic = positiveRangeDistance(capabilities.italic, 0);
    if (Number.isFinite(positiveItalic)) return [2, positiveItalic];
    return [3, 0];
  }
  if (capabilities.oblique && capabilities.oblique[0] <= 0 && capabilities.oblique[1] >= 0) return [0, 0];
  if (capabilities.italic && capabilities.italic[0] <= 0 && capabilities.italic[1] >= 0) return [0, 0];
  const positiveOblique = positiveRangeDistance(capabilities.oblique, 0);
  if (Number.isFinite(positiveOblique)) return [1, positiveOblique];
  const positiveItalic = positiveRangeDistance(capabilities.italic, 0);
  if (Number.isFinite(positiveItalic)) return [2, positiveItalic];
  const negativeOblique = negativeRangeDistance(capabilities.oblique, 0);
  if (Number.isFinite(negativeOblique)) return [3, negativeOblique];
  return [4, negativeRangeDistance(capabilities.italic, 0)];
}
function compareRank(left, right) {
  const length = Math.max(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    const a = left[index] ?? 0;
    const b = right[index] ?? 0;
    if (a !== b) return a < b ? -1 : 1;
  }
  return 0;
}
function faceCoversText(faceInternal, text) {
  if (!text.length) return false;
  for (const character of text) {
    const codepoint = character.codePointAt(0);
    if (faceInternal.matchUnicodeRanges.some(([from, to]) => codepoint >= from && codepoint <= to)) return true;
  }
  return false;
}
function selectFontFacesForFamily(faces, request) {
  let best = null;
  for (const face of faces) {
    const internal = fontFaceInternals.get(face);
    if (!internal) continue;
    const rank = [
      ...directionalRangeRank(internal.matchWidth, request.width, request.width <= 100),
      ...fontStyleRank(internal.matchStyle, request),
      ...fontWeightRank(internal.matchWeight, request.weight),
      internal.sequence,
    ];
    if (!best || compareRank(rank, best.rank) < 0) best = { face, internal, rank };
  }
  if (!best) return [];
  const keyOf = (internal) => `${internal.width}\0${internal.style}\0${internal.weight}`;
  const key = keyOf(best.internal);
  return faces.filter((face) => {
    const internal = fontFaceInternals.get(face);
    return internal && keyOf(internal) === key;
  });
}
export function findMatchingFontFaces(setInternal, font, text) {
  const request = parseFontShorthand(font);
  if (request.system) return null;
  let faces = [];
  for (const family of request.families) {
    const key = fontCaseless(family);
    const familyFaces = [...setInternal.faces].filter((face) => {
      const internal = fontFaceInternals.get(face);
      return internal && fontCaseless(internal.family) === key;
    });
    if (!familyFaces.length) continue;
    const selected = selectFontFacesForFamily(familyFaces, request);
    if (selected.length) {
      faces = selected;
      break;
    }
  }
  if (!faces.length) return null;
  const filtered = faces.filter((face) => {
    const internal = fontFaceInternals.get(face);
    return internal && faceCoversText(internal, text);
  });
  return { faces: filtered };
}
