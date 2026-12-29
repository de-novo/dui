import { rules, putText, putUnits } from '../worker-rules.mts';
// The canvas values and keywords a drawing state accepts.

// jsdom has no raster canvas. Provide standards-shaped 2D canvas and offscreen
// canvas contexts that validate state, record calls, and rasterize nothing.
// Unsupported context kinds (such as webgl) return null and are recorded.
export const EMPTY_PNG_BASE64 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR42mNgAAIAAAUAAen63NgAAAAASUVORK5CYII=';
export const EMPTY_PNG_BYTES = Uint8Array.from(Buffer.from(EMPTY_PNG_BASE64, 'base64'));
export const CANVAS_MAX_IMAGE_DATA_PIXELS = 16 * 1024 * 1024;
export const CANVAS_MAX_STATE_STACK = 1024;
export const CANVAS_TOKEN = Symbol('dui.canvas');

export const keyword = (field, value) => !!rules.dui_canvas_keyword(putText(field + '\0' + value));
export const scalar = (field, value) => !!rules.dui_canvas_scalar(putText(field), value);

export function isValidCanvasFont(value) {
  putUnits(value);
  return !!rules.dui_canvas_font();
}

export function normalizeCanvasLength(value, fallback = 0) {
  return rules.dui_canvas_length(Number(value), fallback);
}
