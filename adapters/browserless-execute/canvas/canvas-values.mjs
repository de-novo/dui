// The canvas values and keywords a drawing state accepts.

// jsdom has no raster canvas. Provide standards-shaped 2D canvas and offscreen
// canvas contexts that validate state, record calls, and rasterize nothing.
// Unsupported context kinds (such as webgl) return null and are recorded.
export const EMPTY_PNG_BASE64 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR42mNgAAIAAAUAAen63NgAAAAASUVORK5CYII=';
export const EMPTY_PNG_BYTES = Uint8Array.from(Buffer.from(EMPTY_PNG_BASE64, 'base64'));
export const CANVAS_MAX_IMAGE_DATA_PIXELS = 16 * 1024 * 1024;
export const CANVAS_MAX_STATE_STACK = 1024;
export const CANVAS_TOKEN = Symbol('dui.canvas');

export const CANVAS_COMPOSITE_OPS = new Set([
  'source-over', 'source-in', 'source-out', 'source-atop',
  'destination-over', 'destination-in', 'destination-out', 'destination-atop',
  'lighter', 'copy', 'xor', 'multiply', 'screen', 'overlay',
  'darken', 'lighten', 'color-dodge', 'color-burn', 'hard-light', 'soft-light',
  'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity',
]);
export const CANVAS_LINE_CAPS = new Set(['butt', 'round', 'square']);
export const CANVAS_LINE_JOINS = new Set(['miter', 'round', 'bevel']);
export const CANVAS_TEXT_ALIGNS = new Set(['start', 'end', 'left', 'right', 'center']);
export const CANVAS_TEXT_BASELINES = new Set(['top', 'hanging', 'middle', 'alphabetic', 'ideographic', 'bottom']);
export const CANVAS_DIRECTIONS = new Set(['ltr', 'rtl', 'inherit']);
export const CANVAS_SMOOTHING_QUALITIES = new Set(['low', 'medium', 'high']);
export const CANVAS_FONT_KERNINGS = new Set(['auto', 'normal', 'none']);
export const CANVAS_FONT_STRETCHES = new Set([
  'ultra-condensed', 'extra-condensed', 'condensed', 'semi-condensed',
  'normal', 'semi-expanded', 'expanded', 'extra-expanded', 'ultra-expanded',
]);
export const CANVAS_FONT_VARIANT_CAPS = new Set([
  'normal', 'small-caps', 'all-small-caps', 'petite-caps',
  'all-petite-caps', 'unicase', 'titling-caps',
]);
export const CANVAS_TEXT_RENDERINGS = new Set([
  'auto', 'optimizeSpeed', 'optimizeLegibility', 'geometricPrecision',
]);
export const CANVAS_PATTERN_REPETITIONS = new Set(['', 'repeat', 'repeat-x', 'repeat-y', 'no-repeat']);
const CANVAS_SYSTEM_FONTS = new Set([
  'caption', 'icon', 'menu', 'message-box', 'small-caption', 'status-bar',
]);
const CANVAS_FONT_SIZE_PATTERN = /(?:^|\s)(?:[0-9]*\.?[0-9]+(?:px|pt|pc|in|cm|mm|q|rem|em|ex|ch|lh|rlh|vw|vh|vmin|vmax|%)|xx-small|x-small|small|medium|large|x-large|xx-large|xxx-large|smaller|larger)(?:\/[^\s]+)?(?:\s+\S)/i;

export function isValidCanvasFont(value) {
  const trimmed = String(value ?? '').trim();
  if (!trimmed) return false;
  if (CANVAS_SYSTEM_FONTS.has(trimmed.toLowerCase())) return true;
  return CANVAS_FONT_SIZE_PATTERN.test(trimmed);
}

export function normalizeCanvasLength(value, fallback = 0) {
  const n = Math.trunc(Number(value));
  return Number.isFinite(n) && n >= 0 ? n : fallback;
}
