// Image data, text metrics, gradients, patterns and paths of the canvas API.
import { observePaths } from '../canvas-frame.mjs';
import { state } from '../host/artifacts.mjs';
import { define, window } from '../host/sandbox.mjs';
import { rules } from '../worker-rules.mts';
import { scalar, CANVAS_TOKEN } from './canvas-values.mjs';
import { normalizeMatrix2D } from './geometry-interfaces.mjs';

export class RecordingImageData {
  constructor(first, second, third, fourth) {
    const ClampedArray = window.Uint8ClampedArray ?? Uint8ClampedArray;
    if (first instanceof ClampedArray || first instanceof Uint8ClampedArray) {
      const sw = Math.trunc(Number(second));
      // A typed array subclass can override length. Read it only after width
      // validation and preserve the original short-circuit order.
      if (!rules.dui_canvas_width(sw)) {
        throw new window.DOMException('The source width is 0 or invalid.', 'IndexSizeError');
      }
      // Keep arithmetic coercion in this realm, including mixed BigInt errors.
      if (first.length === 0 || !rules.dui_canvas_pixels(first.length * 1) || !rules.dui_canvas_whole_rows(sw, first.length * 1)) {
        throw new window.DOMException('The input data length is not a multiple of (4 * width).', 'IndexSizeError');
      }
      const computedHeight = rules.dui_canvas_rows(sw, first.length * 1);
      const sh = third !== undefined && typeof third !== 'object' ? Math.trunc(Number(third)) : computedHeight;
      if (!rules.dui_canvas_height(sh, computedHeight)) {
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
    const result = rules.dui_canvas_image(sw, sh);
    if (result === 1) {
      throw new window.DOMException('The source width or height is 0 or invalid.', 'IndexSizeError');
    }
    if (result === 2) {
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
    rules.dui_canvas_metrics(widthValue, fontSize);
    const [width, zero, ascent, descent, hanging, ideographic] =
      new Float64Array(rules.memory.buffer, rules.dui_numbers(), 6);
    this.width = width;
    this.actualBoundingBoxLeft = zero;
    this.actualBoundingBoxRight = width;
    this.fontBoundingBoxAscent = ascent;
    this.fontBoundingBoxDescent = descent;
    this.actualBoundingBoxAscent = ascent;
    this.actualBoundingBoxDescent = descent;
    this.emHeightAscent = ascent;
    this.emHeightDescent = descent;
    this.hangingBaseline = hanging;
    this.alphabeticBaseline = zero;
    this.ideographicBaseline = ideographic;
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
    if (!scalar('colorStop', n)) {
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
