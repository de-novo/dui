import { rules } from '../worker-rules.mts';
// What each canvas was asked to draw, export or read.
import { CanvasFrame } from '../canvas-frame.mjs';
import { gradientStops } from './canvas-objects.mjs';

export const canvasRecords = new WeakMap();
export const trackedCanvases = [];
export const contextInternals = new WeakMap();

export function ensureCanvasRecord(canvas, kind = 'html-canvas') {
  let record = canvasRecords.get(canvas);
  if (!record) {
    record = {
      canvas,
      kind,
      contextType: null,
      context2d: null,
      contextRequests: [],
      unsupportedContextRequests: [],
      controlTransferred: false,
      pixelReads: 0,
      unresolvedPathQueries: 0,
      callTotal: 0,
      callsByKind: Object.create(null),
      callsByMethod: Object.create(null),
      exports: [],
      textMetrics: { deterministic: 0, unresolved: 0 },
    };
    canvasRecords.set(canvas, record);
    trackedCanvases.push(record);
  }
  return record;
}

export function sortedCountMap(counts) {
  const out = {};
  for (const key of Object.keys(counts).sort()) out[key] = counts[key];
  return out;
}

export function recordCanvasCall(record, kind, method) {
  record.callTotal += 1;
  record.callsByKind[kind] = (record.callsByKind[kind] ?? 0) + 1;
  record.callsByMethod[method] = (record.callsByMethod[method] ?? 0) + 1;
}

export function recordCanvasExport(record, method, type, requestedType) {
  const entry = { method, type, empty: true };
  if (requestedType && requestedType !== type) entry.requestedType = requestedType;
  record.exports.push(entry);
}

export function defaultCanvasState() {
  return {
    fillStyle: '#000000',
    strokeStyle: '#000000',
    globalAlpha: 1,
    globalCompositeOperation: 'source-over',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    miterLimit: 10,
    lineDashOffset: 0,
    shadowBlur: 0,
    shadowColor: 'rgba(0, 0, 0, 0)',
    shadowOffsetX: 0,
    shadowOffsetY: 0,
    font: '10px sans-serif',
    textAlign: 'start',
    textBaseline: 'alphabetic',
    direction: 'inherit',
    letterSpacing: '0px',
    wordSpacing: '0px',
    fontKerning: 'auto',
    fontStretch: 'normal',
    fontVariantCaps: 'normal',
    textRendering: 'auto',
    imageSmoothingEnabled: true,
    imageSmoothingQuality: 'low',
    filter: 'none',
    lineDash: [],
    matrix: [1, 0, 0, 1, 0, 0],
  };
}

export function cloneCanvasState(state) {
  return {
    ...state,
    lineDash: [...state.lineDash],
    matrix: [...state.matrix],
  };
}

export function normalizeContextAttributes(options) {
  const raw = options && typeof options === 'object' ? options : {};
  return {
    alpha: raw.alpha === undefined ? true : Boolean(raw.alpha),
    colorSpace: raw.colorSpace === 'display-p3' ? 'display-p3' : 'srgb',
    desynchronized: Boolean(raw.desynchronized),
    willReadFrequently: Boolean(raw.willReadFrequently),
  };
}

const blockReasons = [undefined, 'control-transferred', 'unsupported-context-request',
  'unresolved-path-query', 'pixel-read', 'pixel-export', 'unresolved-text-metrics'];
export function canvasFrameBlockReason(record) {
  if (!record) return;
  return blockReasons[rules.dui_canvas_block(record.controlTransferred, !!record.unsupportedContextRequests.length,
    !!record.unresolvedPathQueries, !!record.pixelReads, !!record.exports.length, !!record.textMetrics.unresolved)];
}

function readableCanvasFrame(canvas) {
  const record = canvasRecords.get(canvas);
  const internal = contextInternals.get(record?.context2d);
  if (!internal?.frame || canvasFrameBlockReason(record)) return;
  if (internal.dimensions?.takeRecords().length) internal.frame.reject('attribute-resize');
  return internal.frame;
}

// Copy the intrinsic bitmap size without asking the application for properties.
// An own width/height getter can change the source during observation.
export const canvasSizeGetters = {};
export function canvasSourceFrame(canvas, destination) {
  const source = readableCanvasFrame(canvas);
  if (!source || source === destination || source.sourceCount) return;
  const size = offscreenSizes.get(canvas);
  const width = size ? size.width : canvasSizeGetters.width?.call(canvas);
  const height = size ? size.height : canvasSizeGetters.height?.call(canvas);
  return source.evidence(width, height).frame;
}

export function resetCanvasContextBitmap(context) {
  const internal = contextInternals.get(context);
  if (!internal) return;
  internal.stack.length = 0;
  internal.state = defaultCanvasState();
  if (internal.frame) {
    internal.dimensions?.takeRecords();
    internal.frame = new CanvasFrame(defaultCanvasState(), gradientStops, canvasSourceFrame);
  }
}

export const offscreenSizes = new WeakMap();
