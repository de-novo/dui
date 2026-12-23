// Image data, text metrics, gradients, patterns and paths of the canvas API.
import { observePaths } from '../canvas-frame.mjs';
import { state } from '../host/artifacts.mjs';
import { define, window } from '../host/sandbox.mjs';
import { CANVAS_MAX_IMAGE_DATA_PIXELS, CANVAS_TOKEN } from './canvas-values.mjs';
import { normalizeMatrix2D } from './geometry-interfaces.mjs';

export class RecordingImageData {
  constructor(first, second, third, fourth) {
    const ClampedArray = window.Uint8ClampedArray ?? Uint8ClampedArray;
    if (first instanceof ClampedArray || first instanceof Uint8ClampedArray) {
      const sw = Math.trunc(Number(second));
      if (!Number.isFinite(sw) || sw <= 0) {
        throw new window.DOMException('The source width is 0 or invalid.', 'IndexSizeError');
      }
      if (first.length === 0 || first.length % 4 !== 0 || (first.length / 4) % sw !== 0) {
        throw new window.DOMException('The input data length is not a multiple of (4 * width).', 'IndexSizeError');
      }
      const computedHeight = first.length / 4 / sw;
      const sh = third !== undefined && typeof third !== 'object' ? Math.trunc(Number(third)) : computedHeight;
      if (!Number.isFinite(sh) || sh <= 0 || sh !== computedHeight) {
        throw new window.DOMException('The source height does not match the input data length.', 'IndexSizeError');
      }
      const settings = typeof third === 'object' ? third : fourth;
      this.width = sw;
      this.height = sh;
      this.data = first;
      this.colorSpace = settings?.colorSpace ?? 'srgb';
      return;
    }
    const sw = Math.trunc(Number(first));
    const sh = Math.trunc(Number(second));
    if (!Number.isFinite(sw) || !Number.isFinite(sh) || sw <= 0 || sh <= 0) {
      throw new window.DOMException('The source width or height is 0 or invalid.', 'IndexSizeError');
    }
    if (sw * sh > CANVAS_MAX_IMAGE_DATA_PIXELS) {
      throw new window.RangeError('ImageData size exceeds worker limit');
    }
    const settings = typeof third === 'object' ? third : undefined;
    this.width = sw;
    this.height = sh;
    this.data = new ClampedArray(sw * sh * 4);
    this.colorSpace = settings?.colorSpace ?? 'srgb';
  }
  get [Symbol.toStringTag]() { return 'ImageData'; }
}

export class RecordingTextMetrics {
  constructor(token, widthValue, fontSize) {
    if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
    const measurable = Number.isFinite(widthValue) && Number.isFinite(fontSize);
    this.width = measurable ? widthValue : NaN;
    this.actualBoundingBoxLeft = measurable ? 0 : NaN;
    this.actualBoundingBoxRight = measurable ? widthValue : NaN;
    this.fontBoundingBoxAscent = measurable ? fontSize * 0.8 : NaN;
    this.fontBoundingBoxDescent = measurable ? fontSize * 0.2 : NaN;
    this.actualBoundingBoxAscent = measurable ? fontSize * 0.8 : NaN;
    this.actualBoundingBoxDescent = measurable ? fontSize * 0.2 : NaN;
    this.emHeightAscent = measurable ? fontSize * 0.8 : NaN;
    this.emHeightDescent = measurable ? fontSize * 0.2 : NaN;
    this.hangingBaseline = measurable ? fontSize * 0.64 : NaN;
    this.alphabeticBaseline = measurable ? 0 : NaN;
    this.ideographicBaseline = measurable ? -fontSize * 0.2 : NaN;
  }
  get [Symbol.toStringTag]() { return 'TextMetrics'; }
}

export const gradientStops = new WeakMap();
export class RecordingCanvasGradient {
  constructor(token, kind, coordinates) {
    if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
    gradientStops.set(this, { kind, coordinates, stops: [] });
  }
  get [Symbol.toStringTag]() { return 'CanvasGradient'; }
  addColorStop(offset, color) {
    const n = Number(offset);
    if (!Number.isFinite(n) || n < 0 || n > 1) {
      throw new window.DOMException('The provided offset is outside the range [0, 1].', 'IndexSizeError');
    }
    gradientStops.get(this).stops.push({ offset: n, color: String(color) });
  }
}

const patternTransforms = new WeakMap();
export class RecordingCanvasPattern {
  constructor(token) {
    if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
    patternTransforms.set(this, [1, 0, 0, 1, 0, 0]);
  }
  get [Symbol.toStringTag]() { return 'CanvasPattern'; }
  setTransform(matrix) {
    patternTransforms.set(this, normalizeMatrix2D(matrix));
  }
}

class RecordingPath2D {
  constructor() {}
  get [Symbol.toStringTag]() { return 'Path2D'; }
  addPath() {}
  closePath() {}
  moveTo() {}
  lineTo() {}
  bezierCurveTo() {}
  quadraticCurveTo() {}
  arc() {}
  arcTo() {}
  ellipse() {}
  rect() {}
  roundRect() {}
}
export function installCanvasInterfaces() {
  if (!window.ImageData) define('ImageData', RecordingImageData);
  if (!window.TextMetrics) define('TextMetrics', RecordingTextMetrics);
  if (!window.CanvasGradient) define('CanvasGradient', RecordingCanvasGradient);
  if (!window.CanvasPattern) define('CanvasPattern', RecordingCanvasPattern);
  if (!window.Path2D) define('Path2D', state.canvasFrame === true ? observePaths(RecordingPath2D) : RecordingPath2D);
}
