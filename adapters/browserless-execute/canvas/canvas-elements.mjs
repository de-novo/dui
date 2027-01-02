// canvas elements and OffscreenCanvas.
import { rules, putText } from '../worker-rules.mts';
import { observeCanvasCalls } from '../canvas-frame.mjs';
import { xpath } from '../host/paths.mts';
import { state } from '../host/artifacts.mjs';
import { canvasProperties, observedElements } from '../host/node-type.mts';
import { define, window } from '../host/sandbox.mjs';
import { scheduleVirtual } from '../time/timer-arguments.mts';
import {
  canvasFrameBlockReason, canvasRecords, canvasSizeGetters, contextInternals, ensureCanvasRecord,
  offscreenSizes, recordCanvasCall, recordCanvasExport, resetCanvasContextBitmap, sortedCountMap,
  trackedCanvases,
} from './canvas-records.mjs';
import { CANVAS_TOKEN, EMPTY_PNG_BASE64, EMPTY_PNG_BYTES, normalizeCanvasLength } from './canvas-values.mjs';
import { createRecordingContext2DClass } from './context-2d.mjs';

const CanvasRenderingContext2D = createRecordingContext2DClass('CanvasRenderingContext2D');
const OffscreenCanvasRenderingContext2D = createRecordingContext2DClass('OffscreenCanvasRenderingContext2D');
export function installCanvasContexts() {
  if (state.canvasFrame === true) {
    observeCanvasCalls(CanvasRenderingContext2D.prototype, contextInternals);
    observeCanvasCalls(OffscreenCanvasRenderingContext2D.prototype, contextInternals);
  }
  define('CanvasRenderingContext2D', CanvasRenderingContext2D);
  define('OffscreenCanvasRenderingContext2D', OffscreenCanvasRenderingContext2D);
}

function acquireCanvasContext(canvas, contextId, options, kind, ContextCtor) {
  const record = ensureCanvasRecord(canvas, kind);
  const type = String(contextId);
  const action = rules.dui_canvas_context(record.controlTransferred, putText(type), record.contextType === null);
  if (action === 0) {
    record.contextRequests.push({ type, supported: false });
    throw new window.DOMException(
      'Cannot get context from a canvas that has transferred its control to offscreen.',
      'InvalidStateError',
    );
  }
  if (action >= 2) {
    if (action === 2) {
      record.contextType = '2d';
      record.context2d = new ContextCtor(CANVAS_TOKEN, canvas, record, options);
    }
    const supported = record.contextType === '2d';
    record.contextRequests.push({ type, supported });
    return supported ? record.context2d : null;
  }
  record.contextRequests.push({ type, supported: false });
  if (!record.unsupportedContextRequests.includes(type)) {
    record.unsupportedContextRequests.push(type);
  }
  return null;
}

function emptyCanvasDataUrl(canvas, type, record) {
  const requestedType = type === undefined ? 'image/png' : String(type).trim().toLowerCase();
  const normalizedType = 'image/png';
  recordCanvasExport(record, 'toDataURL', normalizedType, requestedType);
  const w = normalizeCanvasLength(canvas.width, 0);
  const h = normalizeCanvasLength(canvas.height, 0);
  if (w === 0 || h === 0) return 'data:,';
  return `data:${normalizedType};base64,${EMPTY_PNG_BASE64}`;
}

function emptyCanvasBlob(canvas, type, record, method) {
  const requestedType = type === undefined ? 'image/png' : String(type).trim().toLowerCase();
  const normalizedType = 'image/png';
  recordCanvasExport(record, method, normalizedType, requestedType);
  const w = normalizeCanvasLength(canvas.width, 0);
  const h = normalizeCanvasLength(canvas.height, 0);
  if (w === 0 || h === 0) return null;
  const BlobCtor = window.Blob ?? globalThis.Blob;
  return new BlobCtor([EMPTY_PNG_BYTES], { type: normalizedType });
}

function installHtmlCanvasMethods() {
  const canvasProto = window.HTMLCanvasElement.prototype;
  Object.defineProperty(canvasProto, 'getContext', {
    configurable: true,
    writable: true,
    value(kind, options) {
      return acquireCanvasContext(this, kind, options, 'html-canvas', CanvasRenderingContext2D);
    },
  });
  Object.defineProperty(canvasProto, 'toDataURL', {
    configurable: true,
    writable: true,
    value(type) {
      const record = ensureCanvasRecord(this, 'html-canvas');
      return emptyCanvasDataUrl(this, type, record);
    },
  });
  Object.defineProperty(canvasProto, 'toBlob', {
    configurable: true,
    writable: true,
    value(callback, type) {
      if (typeof callback !== 'function') {
        throw new window.TypeError("Failed to execute 'toBlob': callback must be a function.");
      }
      const record = ensureCanvasRecord(this, 'html-canvas');
      const blob = emptyCanvasBlob(this, type, record, 'toBlob');
      scheduleVirtual(() => callback(blob), 0, [], false);
    },
  });
  Object.defineProperty(canvasProto, 'transferControlToOffscreen', {
    configurable: true,
    writable: true,
    value() {
      const record = ensureCanvasRecord(this, 'html-canvas');
      if (record.contextType !== null || record.controlTransferred) {
        throw new window.DOMException(
          'Cannot transfer control from a canvas that has a rendering context or transferred control.',
          'InvalidStateError',
        );
      }
      const width = normalizeCanvasLength(this.width, 300);
      const height = normalizeCanvasLength(this.height, 150);
      const offscreen = new window.OffscreenCanvas(width, height);
      record.controlTransferred = true;
      return offscreen;
    },
  });
}
function installHtmlCanvasSize() {
  const canvasProto = window.HTMLCanvasElement.prototype;
  for (const dim of ['width', 'height']) {
    const desc = Object.getOwnPropertyDescriptor(canvasProto, dim);
    if (desc?.get && desc?.set) {
      canvasSizeGetters[dim] = desc.get;
      Object.defineProperty(canvasProto, dim, {
        configurable: true,
        enumerable: desc.enumerable ?? true,
        get() { return desc.get.call(this); },
        set(value) {
          const record = canvasRecords.get(this);
          if (record?.controlTransferred) {
            throw new window.DOMException(
              'Cannot resize a canvas that has transferred its control to offscreen.',
              'InvalidStateError',
            );
          }
          desc.set.call(this, value);
          if (record?.context2d) resetCanvasContextBitmap(record.context2d);
        },
      });
    }
  }
}
class SandboxOffscreenCanvas {
  constructor(w, h) {
    offscreenSizes.set(this, {
      width: normalizeCanvasLength(w, 0),
      height: normalizeCanvasLength(h, 0),
    });
  }
  get [Symbol.toStringTag]() { return 'OffscreenCanvas'; }
  get width() { return offscreenSizes.get(this).width; }
  set width(value) {
    offscreenSizes.get(this).width = normalizeCanvasLength(value, 0);
    const record = canvasRecords.get(this);
    if (record?.context2d) resetCanvasContextBitmap(record.context2d);
  }
  get height() { return offscreenSizes.get(this).height; }
  set height(value) {
    offscreenSizes.get(this).height = normalizeCanvasLength(value, 0);
    const record = canvasRecords.get(this);
    if (record?.context2d) resetCanvasContextBitmap(record.context2d);
  }
  getContext(kind, options) {
    return acquireCanvasContext(this, kind, options, 'offscreen-canvas', OffscreenCanvasRenderingContext2D);
  }
  convertToBlob(options = {}) {
    const record = ensureCanvasRecord(this, 'offscreen-canvas');
    const blob = emptyCanvasBlob(this, options?.type, record, 'convertToBlob');
    if (!blob) {
      return window.Promise.reject(
        new window.DOMException('The canvas width or height is 0.', 'IndexSizeError'),
      );
    }
    return window.Promise.resolve(blob);
  }
  transferToImageBitmap() {
    const record = ensureCanvasRecord(this, 'offscreen-canvas');
    recordCanvasCall(record, 'image', 'transferToImageBitmap');
    contextInternals.get(record.context2d)?.frame?.reject('bitmap-transfer');
    return { width: this.width, height: this.height, close() {} };
  }
}
export function installCanvasElements() {
  if (window.HTMLCanvasElement) {
    installHtmlCanvasMethods();
    installHtmlCanvasSize();
  }
  if (!window.OffscreenCanvas) define('OffscreenCanvas', SandboxOffscreenCanvas);
}

function serializedCanvasEvidence(element) {
  const record = canvasRecords.get(element);
  const { width, height, connected } = canvasProperties(element, canvasSizeGetters, offscreenSizes);
  const w = normalizeCanvasLength(width, 300);
  const h = normalizeCanvasLength(height, 150);
  const internal = contextInternals.get(record?.context2d);
  let evidence;
  if (record?.kind === 'html-canvas' && connected) {
    if (internal?.frame) {
      if (internal.dimensions?.takeRecords().length) internal.frame.reject('attribute-resize');
      const recorded = internal.frame.evidence(w, h);
      const blocked = canvasFrameBlockReason(record);
      evidence = recorded.frame && blocked ? { frameUnavailable: blocked } : recorded;
    } else {
      evidence = { frameUnavailable: canvasFrameBlockReason(record) ?? 'unresolved-read' };
    }
  }
  return {
    kind: record?.kind ?? 'html-canvas',
    connected,
    status: 'unrenderable',
    ...(evidence?.frame ? {} : { reason: 'canvas drawing not rasterized' }),
    ...evidence,
    intrinsicSize: { width: w, height: h },
    contextType: record?.contextType ?? null,
    contextRequests: record ? [...record.contextRequests] : [],
    unsupportedContextRequests: record ? [...record.unsupportedContextRequests] : [],
    controlTransferred: Boolean(record?.controlTransferred),
    calls: record
      ? {
          total: record.callTotal,
          byKind: sortedCountMap(record.callsByKind),
          byMethod: sortedCountMap(record.callsByMethod),
        }
      : { total: 0, byKind: {}, byMethod: {} },
    exports: record ? [...record.exports] : [],
    textMetrics: record
      ? { ...record.textMetrics }
      : { deterministic: 0, unresolved: 0 },
  };
}

export function collectCanvases() {
  const out = [];
  const seen = new WeakSet();
  for (const element of observedElements(window.document, 'canvas')) {
    seen.add(element);
    out.push({
      xpath: xpath(element),
      ...serializedCanvasEvidence(element),
    });
  }
  for (const record of trackedCanvases) {
    if (seen.has(record.canvas)) continue;
    seen.add(record.canvas);
    out.push(serializedCanvasEvidence(record.canvas));
  }
  return out;
}
