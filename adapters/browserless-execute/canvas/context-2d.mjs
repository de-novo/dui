// The recording 2D context.
import { hostObserver } from '../host/observers.mts';
import { isElement } from '../host/node-type.mts';
import { CanvasFrame } from '../canvas-frame.mjs';
import { xpath } from '../host/paths.mts';
import { state } from '../host/artifacts.mjs';
import { window } from '../host/sandbox.mjs';
import { recordMeasurementRead } from '../layout/box-lookups.mjs';
import { noteNonFiniteLayoutAnswer, recordDeterministicMeasurement } from '../layout/reads.mjs';
import { rectFrom } from '../svg/svg-geometry.mjs';
import {
  deterministicTextWidth, parseCanvasFontSize, parseCanvasLetterSpacing,
} from '../text/deterministic-text.mjs';
import {
  RecordingCanvasGradient, RecordingCanvasPattern, RecordingImageData, RecordingTextMetrics,
  gradientStops,
} from './canvas-objects.mjs';
import {
  canvasSourceFrame, cloneCanvasState, contextInternals, defaultCanvasState,
  normalizeContextAttributes, recordCanvasCall, resetCanvasContextBitmap,
} from './canvas-records.mjs';
import {
  CANVAS_COMPOSITE_OPS, CANVAS_DIRECTIONS, CANVAS_FONT_KERNINGS, CANVAS_FONT_STRETCHES,
  CANVAS_FONT_VARIANT_CAPS, CANVAS_LINE_CAPS, CANVAS_LINE_JOINS, CANVAS_MAX_STATE_STACK,
  CANVAS_PATTERN_REPETITIONS, CANVAS_SMOOTHING_QUALITIES, CANVAS_TEXT_ALIGNS, CANVAS_TEXT_BASELINES,
  CANVAS_TEXT_RENDERINGS, CANVAS_TOKEN, isValidCanvasFont,
} from './canvas-values.mjs';
import { RecordingDOMMatrix, multiply2D, normalizeMatrix2D } from './geometry-interfaces.mjs';

let frameSurfaces = 0;

export function createRecordingContext2DClass(tagName) {
  return class RecordingContext2D {
    constructor(token, canvas, record, options) {
      if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
      contextInternals.set(this, {
        canvas,
        record,
        attributes: normalizeContextAttributes(options),
        state: defaultCanvasState(),
        stack: [],
      });
      if (state.canvasFrame === true && frameSurfaces < 8) {
        const internal = contextInternals.get(this);
        if (!internal.attributes.alpha || internal.attributes.colorSpace !== 'srgb') return;
        frameSurfaces++;
        internal.frame = new CanvasFrame(defaultCanvasState(), gradientStops, canvasSourceFrame);
        if (record.kind !== 'html-canvas') return;
        // Attribute writes bypass the IDL reset hook. Fail closed even on a same-size write.
        internal.dimensions = hostObserver(window, () => internal.frame.reject('attribute-resize'));
        internal.dimensions.observe(canvas, { attributes: true, attributeFilter: ['width', 'height'] });
      }
    }
    get [Symbol.toStringTag]() { return tagName; }
    get canvas() { return contextInternals.get(this).canvas; }

    get fillStyle() { return contextInternals.get(this).state.fillStyle; }
    set fillStyle(value) {
      const internal = contextInternals.get(this);
      if (typeof value === 'string') {
        if (value.trim()) internal.state.fillStyle = value;
      } else if (value instanceof RecordingCanvasGradient || value instanceof RecordingCanvasPattern) {
        internal.state.fillStyle = value;
      }
    }
    get strokeStyle() { return contextInternals.get(this).state.strokeStyle; }
    set strokeStyle(value) {
      const internal = contextInternals.get(this);
      if (typeof value === 'string') {
        if (value.trim()) internal.state.strokeStyle = value;
      } else if (value instanceof RecordingCanvasGradient || value instanceof RecordingCanvasPattern) {
        internal.state.strokeStyle = value;
      }
    }
    get globalAlpha() { return contextInternals.get(this).state.globalAlpha; }
    set globalAlpha(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n >= 0 && n <= 1) contextInternals.get(this).state.globalAlpha = n;
    }
    get globalCompositeOperation() { return contextInternals.get(this).state.globalCompositeOperation; }
    set globalCompositeOperation(value) {
      const s = String(value);
      if (CANVAS_COMPOSITE_OPS.has(s)) contextInternals.get(this).state.globalCompositeOperation = s;
    }
    get lineWidth() { return contextInternals.get(this).state.lineWidth; }
    set lineWidth(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n > 0) contextInternals.get(this).state.lineWidth = n;
    }
    get lineCap() { return contextInternals.get(this).state.lineCap; }
    set lineCap(value) {
      const s = String(value);
      if (CANVAS_LINE_CAPS.has(s)) contextInternals.get(this).state.lineCap = s;
    }
    get lineJoin() { return contextInternals.get(this).state.lineJoin; }
    set lineJoin(value) {
      const s = String(value);
      if (CANVAS_LINE_JOINS.has(s)) contextInternals.get(this).state.lineJoin = s;
    }
    get miterLimit() { return contextInternals.get(this).state.miterLimit; }
    set miterLimit(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n > 0) contextInternals.get(this).state.miterLimit = n;
    }
    get lineDashOffset() { return contextInternals.get(this).state.lineDashOffset; }
    set lineDashOffset(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.lineDashOffset = n;
    }
    get shadowBlur() { return contextInternals.get(this).state.shadowBlur; }
    set shadowBlur(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n >= 0) contextInternals.get(this).state.shadowBlur = n;
    }
    get shadowColor() { return contextInternals.get(this).state.shadowColor; }
    set shadowColor(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.shadowColor = s;
    }
    get shadowOffsetX() { return contextInternals.get(this).state.shadowOffsetX; }
    set shadowOffsetX(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.shadowOffsetX = n;
    }
    get shadowOffsetY() { return contextInternals.get(this).state.shadowOffsetY; }
    set shadowOffsetY(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.shadowOffsetY = n;
    }
    get font() { return contextInternals.get(this).state.font; }
    set font(value) {
      const s = String(value ?? '').trim();
      if (isValidCanvasFont(s)) contextInternals.get(this).state.font = s;
    }
    get textAlign() { return contextInternals.get(this).state.textAlign; }
    set textAlign(value) {
      const s = String(value);
      if (CANVAS_TEXT_ALIGNS.has(s)) contextInternals.get(this).state.textAlign = s;
    }
    get textBaseline() { return contextInternals.get(this).state.textBaseline; }
    set textBaseline(value) {
      const s = String(value);
      if (CANVAS_TEXT_BASELINES.has(s)) contextInternals.get(this).state.textBaseline = s;
    }
    get direction() { return contextInternals.get(this).state.direction; }
    set direction(value) {
      const s = String(value);
      if (CANVAS_DIRECTIONS.has(s)) contextInternals.get(this).state.direction = s;
    }
    get letterSpacing() { return contextInternals.get(this).state.letterSpacing; }
    set letterSpacing(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.letterSpacing = s;
    }
    get wordSpacing() { return contextInternals.get(this).state.wordSpacing; }
    set wordSpacing(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.wordSpacing = s;
    }
    get fontKerning() { return contextInternals.get(this).state.fontKerning; }
    set fontKerning(value) {
      const s = String(value);
      if (CANVAS_FONT_KERNINGS.has(s)) contextInternals.get(this).state.fontKerning = s;
    }
    get fontStretch() { return contextInternals.get(this).state.fontStretch; }
    set fontStretch(value) {
      const s = String(value);
      if (CANVAS_FONT_STRETCHES.has(s)) contextInternals.get(this).state.fontStretch = s;
    }
    get fontVariantCaps() { return contextInternals.get(this).state.fontVariantCaps; }
    set fontVariantCaps(value) {
      const s = String(value);
      if (CANVAS_FONT_VARIANT_CAPS.has(s)) contextInternals.get(this).state.fontVariantCaps = s;
    }
    get textRendering() { return contextInternals.get(this).state.textRendering; }
    set textRendering(value) {
      const s = String(value);
      if (CANVAS_TEXT_RENDERINGS.has(s)) contextInternals.get(this).state.textRendering = s;
    }
    get imageSmoothingEnabled() { return contextInternals.get(this).state.imageSmoothingEnabled; }
    set imageSmoothingEnabled(value) { contextInternals.get(this).state.imageSmoothingEnabled = Boolean(value); }
    get imageSmoothingQuality() { return contextInternals.get(this).state.imageSmoothingQuality; }
    set imageSmoothingQuality(value) {
      const s = String(value);
      if (CANVAS_SMOOTHING_QUALITIES.has(s)) contextInternals.get(this).state.imageSmoothingQuality = s;
    }
    get filter() { return contextInternals.get(this).state.filter; }
    set filter(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.filter = s;
    }

    save() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'save');
      if (internal.stack.length < CANVAS_MAX_STATE_STACK) {
        internal.stack.push(cloneCanvasState(internal.state));
      }
    }
    restore() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'restore');
      if (internal.stack.length > 0) internal.state = internal.stack.pop();
    }
    reset() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'reset');
      resetCanvasContextBitmap(this);
    }

    scale(x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'scale');
      const nx = Number(x);
      const ny = Number(y);
      if (Number.isFinite(nx) && Number.isFinite(ny)) {
        internal.state.matrix = multiply2D(internal.state.matrix, [nx, 0, 0, ny, 0, 0]);
      }
    }
    rotate(angle) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'rotate');
      const n = Number(angle);
      if (Number.isFinite(n)) {
        const cos = Math.cos(n);
        const sin = Math.sin(n);
        internal.state.matrix = multiply2D(internal.state.matrix, [cos, sin, -sin, cos, 0, 0]);
      }
    }
    translate(x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'translate');
      const nx = Number(x);
      const ny = Number(y);
      if (Number.isFinite(nx) && Number.isFinite(ny)) {
        internal.state.matrix = multiply2D(internal.state.matrix, [1, 0, 0, 1, nx, ny]);
      }
    }
    transform(a, b, c, d, e, f) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'transform');
      const vals = [Number(a), Number(b), Number(c), Number(d), Number(e), Number(f)];
      if (vals.every(Number.isFinite)) {
        internal.state.matrix = multiply2D(internal.state.matrix, vals);
      }
    }
    setTransform(a, b, c, d, e, f) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'setTransform');
      if (arguments.length === 0) {
        internal.state.matrix = [1, 0, 0, 1, 0, 0];
        return;
      }
      if (arguments.length === 1 && typeof a === 'object' && a !== null) {
        const vals = normalizeMatrix2D(a);
        if (vals.every(Number.isFinite)) internal.state.matrix = vals;
        return;
      }
      const vals = [Number(a), Number(b), Number(c), Number(d), Number(e), Number(f)];
      if (vals.every(Number.isFinite)) internal.state.matrix = vals;
    }
    resetTransform() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'resetTransform');
      internal.state.matrix = [1, 0, 0, 1, 0, 0];
    }
    getTransform() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getTransform');
      return new RecordingDOMMatrix(internal.state.matrix);
    }

    setLineDash(segments) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'setLineDash');
      if (segments == null || typeof segments[Symbol.iterator] !== 'function') {
        throw new window.TypeError("Failed to execute 'setLineDash': argument is not iterable.");
      }
      const parsed = [];
      for (const item of segments) {
        const n = Number(item);
        if (!Number.isFinite(n) || n < 0) return;
        parsed.push(n);
      }
      internal.state.lineDash = parsed.length % 2 === 1 ? parsed.concat(parsed) : parsed;
    }
    getLineDash() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getLineDash');
      return [...internal.state.lineDash];
    }

    clearRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'clearRect'); }
    fillRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'fillRect'); }
    strokeRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'strokeRect'); }

    beginPath() { recordCanvasCall(contextInternals.get(this).record, 'path', 'beginPath'); }
    closePath() { recordCanvasCall(contextInternals.get(this).record, 'path', 'closePath'); }
    moveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'moveTo'); }
    lineTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'lineTo'); }
    bezierCurveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'bezierCurveTo'); }
    quadraticCurveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'quadraticCurveTo'); }
    arc() { recordCanvasCall(contextInternals.get(this).record, 'path', 'arc'); }
    arcTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'arcTo'); }
    ellipse() { recordCanvasCall(contextInternals.get(this).record, 'path', 'ellipse'); }
    rect() { recordCanvasCall(contextInternals.get(this).record, 'path', 'rect'); }
    roundRect() { recordCanvasCall(contextInternals.get(this).record, 'path', 'roundRect'); }

    fill() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'fill'); }
    stroke() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'stroke'); }
    clip() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'clip'); }
    isPointInPath() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'isPointInPath');
      internal.record.unresolvedPathQueries++;
      return false;
    }
    isPointInStroke() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'isPointInStroke');
      internal.record.unresolvedPathQueries++;
      return false;
    }
    drawFocusIfNeeded() { recordCanvasCall(contextInternals.get(this).record, 'query', 'drawFocusIfNeeded'); }
    scrollPathIntoView() { recordCanvasCall(contextInternals.get(this).record, 'query', 'scrollPathIntoView'); }

    fillText() { recordCanvasCall(contextInternals.get(this).record, 'text', 'fillText'); }
    strokeText() { recordCanvasCall(contextInternals.get(this).record, 'text', 'strokeText'); }
    measureText(text) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'text', 'measureText');
      const fontSize = parseCanvasFontSize(internal.state.font);
      const letterSpacingPx = fontSize === null ? null : parseCanvasLetterSpacing(internal.state.letterSpacing, fontSize);
      if (fontSize === null || letterSpacingPx === null) {
        internal.record.textMetrics.unresolved += 1;
        if (isElement(internal.canvas)) {
          recordMeasurementRead(
            internal.canvas,
            'CanvasRenderingContext2D.measureText',
            { key: xpath(internal.canvas), box: null },
          );
        }
        noteNonFiniteLayoutAnswer(internal.canvas, 'CanvasRenderingContext2D.measureText');
        return new RecordingTextMetrics(CANVAS_TOKEN, NaN, NaN);
      }
      const widthValue = deterministicTextWidth(text, fontSize, letterSpacingPx);
      internal.record.textMetrics.deterministic += 1;
      if (
        internal.record.textMetrics.deterministic === 1
        && isElement(internal.canvas)
        && internal.canvas.isConnected
      ) {
        recordDeterministicMeasurement(internal.canvas, 'CanvasRenderingContext2D.measureText',
          rectFrom(0, 0, widthValue, fontSize * 1.2));
      }
      return new RecordingTextMetrics(CANVAS_TOKEN, widthValue, fontSize);
    }

    createLinearGradient(x0, y0, x1, y1) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createLinearGradient');
      const nums = [x0, y0, x1, y1].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createLinearGradient': arguments must be finite.");
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'linear', nums);
    }
    createRadialGradient(x0, y0, r0, x1, y1, r1) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createRadialGradient');
      const nums = [x0, y0, r0, x1, y1, r1].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createRadialGradient': arguments must be finite.");
      }
      if (nums[2] < 0 || nums[5] < 0) {
        throw new window.DOMException('The radius provided is negative.', 'IndexSizeError');
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'radial', nums);
    }
    createConicGradient(startAngle, x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createConicGradient');
      const nums = [startAngle, x, y].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createConicGradient': arguments must be finite.");
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'conic', nums);
    }
    createPattern(image, repetition = 'repeat') {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createPattern');
      const rep = repetition === null ? 'repeat' : String(repetition);
      if (!CANVAS_PATTERN_REPETITIONS.has(rep)) {
        throw new window.DOMException(`The provided repetition '${rep}' is invalid.`, 'SyntaxError');
      }
      return image ? new RecordingCanvasPattern(CANVAS_TOKEN) : null;
    }

    drawImage() { recordCanvasCall(contextInternals.get(this).record, 'image', 'drawImage'); }
    createImageData(sw, sh) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'pixel', 'createImageData');
      if (sw && typeof sw === 'object' && 'width' in sw && 'height' in sw) {
        return new RecordingImageData(Math.abs(Math.trunc(Number(sw.width))), Math.abs(Math.trunc(Number(sw.height))));
      }
      return new RecordingImageData(Math.abs(Math.trunc(Number(sw))), Math.abs(Math.trunc(Number(sh))));
    }
    getImageData(sx, sy, sw, sh, settings) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'pixel', 'getImageData');
      if (![sx, sy, sw, sh].map(Number).every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'getImageData': coordinates must be finite.");
      }
      const w = Math.abs(Math.trunc(Number(sw)));
      const h = Math.abs(Math.trunc(Number(sh)));
      const frame = internal.frame;
      if (w && h && (!frame || frame.failure || frame.painted)) internal.record.pixelReads++;
      return new RecordingImageData(w, h, settings);
    }
    putImageData() { recordCanvasCall(contextInternals.get(this).record, 'pixel', 'putImageData'); }

    getContextAttributes() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getContextAttributes');
      return { ...internal.attributes };
    }
    isContextLost() {
      recordCanvasCall(contextInternals.get(this).record, 'query', 'isContextLost');
      return false;
    }
  };
}
