// The geometry API of elements and ranges, answered from proven boxes.
import { isElement } from '../host/node-type.mts';
import { xpath } from '../host/paths.mts';
import { sha256Hex } from '../host/digest.mjs';
import { height, liveResizeEnabled, width } from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { documentParsingMode } from '../network/served-resources.mts';
import {
  measurementBoxFor, nodeConnected, nodeDocument, nodeRoot, recordMeasurementRead,
} from './box-lookups.mjs';
import { dimensionWrites, dimensionWritesTruncated } from './dimension-writes.mjs';
import { currentRectangle, keepReadTimeSnapshot, rectanglePaths } from './live-rectangles.mjs';
import {
  capturingReadTime, finiteMeasurement, measurementReadCount, noteNonFiniteLayoutAnswer,
  rectMeasurementAnswer, roundedMeasurement, setCapturingReadTime, viewportScrollReads,
} from './reads.mjs';
import {
  boxLookups, boxLookupsAligned, layoutMeasurements, priorLookupIndex,
} from './replay.mjs';
import { elementScrollOffset, hasElementScroll, viewportScroll } from './scroll-state.mjs';
import { liveDocumentSnapshot, snapshotLimit } from './snapshot-exchange.mjs';
import {
  probeText, probeTexts, probeWords, repeatedProbePaths, scheduledProbePaths, seenProbePaths,
  textRectangle,
} from './text-probes.mjs';

export function rectObject(x, y, widthValue, heightValue) {
  return {
    x,
    y,
    width: widthValue,
    height: heightValue,
    top: y,
    right: x + widthValue,
    bottom: y + heightValue,
    left: x,
    toJSON() {
      return {
        x: this.x,
        y: this.y,
        width: this.width,
        height: this.height,
        top: this.top,
        right: this.right,
        bottom: this.bottom,
        left: this.left,
      };
    },
  };
}
export function unknownRect() {
  return rectObject(NaN, NaN, NaN, NaN);
}
export function transformNeedsVisualRect(element) {
  for (let current = element; current; current = current.parentElement) {
    const transform = `${current.style?.getPropertyValue?.('transform') ?? ''} ${current.getAttribute?.('transform') ?? ''}`.toLowerCase();
    if (/matrix\([^)]*\)/.test(transform)) {
      const values = /matrix\(([^)]*)\)/.exec(transform)?.[1].split(',').map((part) => Number(part.trim())) ?? [];
      if (values.length >= 4 && (Math.abs(values[0] - 1) > 1e-9 || Math.abs(values[1]) > 1e-9 || Math.abs(values[2]) > 1e-9 || Math.abs(values[3] - 1) > 1e-9)) return true;
    }
    if (/(scale|rotate|skew|matrix3d|perspective)\(/.test(transform)) return true;
  }
  return false;
}

let readTimeTarget;
let recoveredRectangle = false;
// Reading a real box can make a virtualized list mount more children.
// This set schedules work only. It never supplies coordinates.
const measuredParents = new WeakSet();
export const movedMetrics = new Set(layoutMeasurements.movedMetrics ?? []);

// Records one read of an out-of-flow text leaf for the next batch of shaped runs.
// False means the run cannot be tracked, so the settled box proves nothing for it.
function noteTextProbe(found, text) {
  // An untracked text run cannot prove which string the settled box sized.
  if (found.key.length > 512 || !boxLookups[found.lookupIndex] ||
      (seenProbePaths.has(found.key) && repeatedProbePaths.size >= 256 &&
       !repeatedProbePaths.has(found.key) && !scheduledProbePaths.has(found.key))) {
    return false;
  }
  if (seenProbePaths.has(found.key)) repeatedProbePaths.add(found.key);
  seenProbePaths.add(found.key);
  if (text.length <= 128 && probeTexts.size < 256) {
    probeTexts.add(text);
    // A later pass may measure words individually after line breaking.
    // These are only glyph runs to shape, never extra application reads.
    for (const word of text.split(/[ \t\n\r]+/)) {
      if (word && probeWords.size < 256) probeWords.add(word);
    }
  }
  return true;
}
function scheduledTextLookup(element, found, text) {
  const box = text === null ? null : textRectangle(element, found.key, text);
  // Convergence must include the string ordinal and its measured geometry.
  // Keep the temporary string dictionary out of the published read records.
  if (boxLookups[found.lookupIndex]) {
    const ordinal = layoutMeasurements.probeTexts?.indexOf(text);
    const identity = ordinal === -1 && box ? sha256Hex(text) : ordinal;
    boxLookups[found.lookupIndex].textRun = [identity,
      box ? box.x - viewportScroll.x : null, box ? box.y - viewportScroll.y : null, box?.width, box?.height];
  }
  return { ...found, box, repeatable: false, readTime: box ? true : undefined };
}
// A live layout may answer a path that an earlier pass or this pass scheduled.
function scheduledRectangleLookup(element, api, found, previousLookup) {
  const wasMeasured = boxLookupsAligned && previousLookup?.measuredAtRead && previousLookup.xpath === found.key;
  // A script that threw on its first unknown rectangle can now reach a
  // second read. Only the independent retry can schedule it. The same
  // snapshot and lookup budgets apply, and no prior geometry is reused.
  if (layoutMeasurements.followRectangleReads && recoveredRectangle &&
      api === 'getBoundingClientRect' && !found.box && !capturingReadTime &&
      rectanglePaths.size < 256 && boxLookups[found.lookupIndex]) {
    rectanglePaths.add(found.key);
  }
  if (!liveResizeEnabled || !rectanglePaths.has(found.key) || (found.box && !wasMeasured) || capturingReadTime) return null;
  const box = currentRectangle(element, found.key);
  if (!box && !wasMeasured) return null;
  if (box && api === 'getBoundingClientRect') recoveredRectangle = true;
  if (boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].measuredAtRead = true;
  return { ...found, box, readTime: box ? true : undefined };
}
function mountedSiblingLookup(element, api, found) {
  if (!liveResizeEnabled || api !== 'getBoundingClientRect' || capturingReadTime ||
      !element.parentElement || !element.isConnected || layoutMeasurements.readTime) return null;
  if (found.box && !found.box.hidden && !found.box.inline) measuredParents.add(element.parentElement);
  // Reserve the live layout budget for the flow. Transient out-of-flow
  // probes can create an extra document for every item in a long list.
  if (found.box || !measuredParents.has(element.parentElement) ||
      ['absolute', 'fixed'].includes(element.style?.position)) return null;
  const box = currentRectangle(element, found.key, 'siblings');
  // Viewport offsets are subtracted exactly once by measuredRectFrom.
  // Fixed or sticky ancestors can make that subtraction unsafe.
  if (!box || ((viewportScroll.x || viewportScroll.y) && box.viewportAnchored)) return null;
  return { ...found, box, readTime: true, repeatable: false };
}
function sameDimensionWrites(prior) {
  return dimensionWrites.length === prior.length && dimensionWrites.every((write, i) =>
    write.property === prior[i]?.property && write.afterRead === prior[i]?.afterRead &&
    write.precedingNonFiniteRead === prior[i]?.precedingNonFiniteRead);
}
// Answers the one read whose box the host measured in the document before its write.
function prewriteLookup(element, api, found) {
  const request = layoutMeasurements.readTime;
  if (!request || capturingReadTime) return found;
  // Preserve unresolved earlier reads across replay. Later settled answers
  // can depend on this very snapshot and cannot prove its input state.
  const priorUnknown = request.box && request.unknownPrefix?.[measurementReadCount];
  if (boxLookupsAligned && priorUnknown?.api === api && priorUnknown.xpath === found.key)
    return { ...found, box: null };
  const previous = request.previousBox && measurementReadCount + 2 === request.index &&
    api === 'getBoundingClientRect' && found.key === request.previousXpath;
  if (!previous && found.key !== request.xpath) return found;
  const first = measurementReadCount + 1 === request.index && api === request.api;
  const companion = request.pair && measurementReadCount === request.index &&
    api === 'getClientRects' && element === readTimeTarget;
  if (!first && !companion && !previous) return found;
  // A later settled box can itself depend on the replayed answer. Do not
  // substitute that box when the pre-write document stops matching.
  const unproven = request.box ? { ...found, box: null } : found;
  if (!boxLookupsAligned || !element.isConnected || hasElementScroll ||
      viewportScroll.x || viewportScroll.y || dimensionWritesTruncated ||
      !sameDimensionWrites(request.priorWrites ?? [])) return unproven;
  try {
    setCapturingReadTime(true);
    const doc = window.document;
    if (snapshotLimit(doc)) return unproven;
    const snapshot = liveDocumentSnapshot(doc);
    const bytes = JSON.stringify(snapshot);
    if (Buffer.byteLength(bytes) > 1048576) return unproven;
    const digest = sha256Hex(bytes);
    if (!request.box) {
      if (first && !found.box) keepReadTimeSnapshot({ ...snapshot, digest });
      return unproven;
    }
    const box = previous ? request.previousBox : request.box;
    if (request.digest !== digest || !finiteMeasurement(box)) return unproven;
    if (first) readTimeTarget = element;
    return { ...found, box, readTime: true };
  } catch {
    // An unavailable snapshot cannot authorize a measurement.
    return unproven;
  } finally {
    setCapturingReadTime(false);
  }
}
export function rectangleLookup(element, api) {
  const previousLookup = layoutMeasurements.lookups[priorLookupIndex];
  const found = measurementBoxFor(element, false, api);
  if (found.disconnected) return found;
  const text = probeText(element);
  // A diagnostic sample can fill before the first text rectangle. Discovery
  // needs the lookup ordinal for convergence, not a published diagnostic row.
  if (text !== null && !noteTextProbe(found, text)) return { ...found, box: null, repeatable: false };
  if (scheduledProbePaths.has(found.key)) return scheduledTextLookup(element, found, text);
  if (found.deliveryTime || found.flowRead) return found;
  if (liveResizeEnabled && movedMetrics.has(found.key) && !capturingReadTime) {
    return liveMetric(element, found);
  }
  return scheduledRectangleLookup(element, api, found, previousLookup) ??
    mountedSiblingLookup(element, api, found) ??
    prewriteLookup(element, api, found);
}
function measuredRect(element, api) {
  return measuredRectFrom(element, api, rectangleLookup(element, api));
}
export function measuredRectFrom(element, api, found) {
  if (found.box?.hidden) {
    // No associated box. Chrome reports an empty rectangle at the origin.
    const rect = rectObject(0, 0, 0, 0);
    recordMeasurementRead(element, api, found, rectMeasurementAnswer(rect));
    return rect;
  }
  const useVisual = found.box && (transformNeedsVisualRect(element) || found.box.visualRectRequired === true);
  const offset = elementScrollOffset(element);
  const box = !offset || (useVisual && found.box.visualStatus === 'unresolved') ? null : found.box;
  if (!box) {
    recordMeasurementRead(element, api, { ...found, box });
    if (!found.probe) noteNonFiniteLayoutAnswer(element, api);
    const size = found.rectSize;
    if (size && !found.box && api === 'getBoundingClientRect' && !transformNeedsVisualRect(element) &&
        [size.width, size.height].every(value => Number.isFinite(value) && value >= 0)) {
      return rectObject(NaN, NaN, size.width, size.height);
    }
    return unknownRect();
  }
  const visual = useVisual && box.visualStatus !== 'unresolved';
  const rect = rectObject(
    (visual ? (box.visualX ?? box.x) : box.x) - viewportScroll.x - offset.x,
    (visual ? (box.visualY ?? box.y) : box.y) - viewportScroll.y - offset.y,
    visual ? (box.visualWidth ?? box.width) : box.width,
    visual ? (box.visualHeight ?? box.height) : box.height,
  );
  recordMeasurementRead(element, api, { ...found, box }, rectMeasurementAnswer(rect));
  return rect;
}
function liveMetric(element, found) {
  const box = currentRectangle(element, found.key);
  if (boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].measuredAtRead = true;
  return { ...found, box, repeatable: false, readTime: box ? true : undefined };
}
// Integer DOM metrics come precomputed with each proven box (pixel-snapped as Chrome
// reports them). A metric the box does not carry is unproven and answers NaN.
function measuredNumber(element, api) {
  const sizeOnly = api === 'offsetWidth' || api === 'offsetHeight';
  const client = api === 'clientWidth' || api === 'clientHeight';
  const sizeProbe = client && element !== window.document.documentElement;
  let found = measurementBoxFor(element, sizeOnly || sizeProbe, api);
  // A settled size schedules a live check only. Mutations can change the
  // grid or its available space while the element keeps exactly the same path.
  if (sizeProbe && found.box?.sizeOnly) {
    const box = liveResizeEnabled && boxLookupsAligned && Number.isFinite(found.box[api])
      ? currentRectangle(element, found.key, 'clientSize') : null;
    found = { ...found, box, readTime: box ? true : undefined };
  }
  const viewportClient = client && element === window.document.documentElement &&
    window.document.compatMode === 'CSS1Compat';
  if ((sizeOnly || client) && liveResizeEnabled && !capturingReadTime &&
      !found.disconnected && !found.flowRead && !found.deliveryTime &&
      (movedMetrics.has(found.key) ||
       (layoutMeasurements.followRectangleReads && recoveredRectangle && !viewportClient &&
        !found.box && found.key.length <= 512 && boxLookups[found.lookupIndex] &&
        (rectanglePaths.has(found.key) || rectanglePaths.size < 256)))) {
    // A successful rectangle can unlock a size read before the next
    // mutation. Only a fresh full box can supply its pixel-snapped metric.
    if (layoutMeasurements.followRectangleReads) rectanglePaths.add(found.key);
    found = liveMetric(element, found);
    if (boxLookups[found.lookupIndex]) {
      boxLookups[found.lookupIndex].metricAtRead = [api, found.box?.[api] ?? null];
    }
  }
  let value = found.disconnected ? 0 : found.box?.[api];
  let proofBox = found.box;
  // A settled document only schedules a fresh measurement. Appending a
  // sibling can change the scrolling area without moving the root itself.
  if (element === window.document.documentElement && (api === 'scrollWidth' || api === 'scrollHeight')) {
    const field = api === 'scrollWidth' ? 'viewportScrollWidth' : 'viewportScrollHeight';
    proofBox = documentParsingMode(window.document) === 'no-quirks' && liveResizeEnabled &&
      rectanglePaths.has(found.key) && Number.isFinite(found.box?.[field])
      ? currentRectangle(element, found.key) : null;
    value = proofBox?.[field];
    viewportScrollReads[api === 'scrollWidth' ? 'width' : 'height']++;
    if (!Number.isFinite(value)) viewportScrollReads[api === 'scrollWidth' ? 'unknownWidth' : 'unknownHeight']++;
    if (boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].metricAtRead = [api, value ?? null];
  }
  // CSSOM View §7.1: in standards mode the root element's client width and height are
  // the viewport dimensions excluding scrollbars, independent of the root element's own
  // CSS box. The reference engine runs without scrollbars, so they equal the inner size.
  if (element === window.document.documentElement && window.document.compatMode === 'CSS1Compat') {
    if (api === 'clientWidth') value = width;
    if (api === 'clientHeight') value = height;
    if (api === 'clientWidth' || api === 'clientHeight') {
      proofBox ??= { viewportRootClientArea: true };
    }
  }
  if (typeof value !== 'number' || !Number.isFinite(value)) value = NaN;
  const known = Number.isFinite(value) ? { ...found, box: proofBox } : { ...found, box: null, metricUnavailable: found.box ? true : undefined };
  recordMeasurementRead(element, api, known, roundedMeasurement(value));
  if (!Number.isFinite(value)) noteNonFiniteLayoutAnswer(element, api);
  return value;
}
// A box without layout (display: none) has no client rects. A non-atomic inline box can
// wrap across lines, and the box tree keeps only its bounding rectangle, so its per-line
// rects are unknown.
function measuredClientRects(element) {
  const found = rectangleLookup(element, 'getClientRects');
  if (found.box?.hidden) {
    recordMeasurementRead(element, 'getClientRects', found, undefined);
    return [];
  }
  if (found.box?.inline) {
    recordMeasurementRead(element, 'getClientRects', { ...found, box: null });
    noteNonFiniteLayoutAnswer(element, 'getClientRects');
    return [unknownRect()];
  }
  return [measuredRectFrom(element, 'getClientRects', found)];
}

// A Range covers fragments of text or nodes, not its container's border box.
// Use the same unknown rectangle sentinel as a wrapping inline element. Only
// a detached tree proves the absence of fragments without text layout.
const rangeAncestor = Object.getOwnPropertyDescriptor(window.Range.prototype, 'commonAncestorContainer').get;
function rangeGeometry(range, list) {
  const node = rangeAncestor.call(range);
  const element = isElement(node) ? node : node.parentElement ?? node;
  const api = list ? 'Range.getClientRects' : 'Range.getBoundingClientRect';
  const detached = !nodeConnected.call(node) && nodeDocument.call(node) === window.document &&
    !(nodeRoot.call(node) instanceof window.ShadowRoot);
  const found = { key: xpath(element), box: detached ? { hidden: true } : null };
  const rect = detached ? rectObject(0, 0, 0, 0) : unknownRect();
  recordMeasurementRead(element, api, found, detached && !list ? rectMeasurementAnswer(rect) : undefined);
  if (!detached) noteNonFiniteLayoutAnswer(element, api);
  if (!list) return rect;
  const rects = detached ? [] : [rect];
  Object.defineProperty(rects, 'item', {
    value(index) { return this[index >>> 0] ?? null; },
  });
  return rects;
}

export const NUMBER_PROPERTIES = [
  'clientWidth', 'clientHeight', 'clientLeft', 'clientTop',
  'offsetWidth', 'offsetHeight', 'offsetLeft', 'offsetTop',
  'scrollWidth', 'scrollHeight',
];

export function installMeasuredGeometry() {
  Object.defineProperties(window.Range.prototype, {
    getBoundingClientRect: {
      configurable: true, writable: true,
      value() { return rangeGeometry(this, false); },
    },
    getClientRects: {
      configurable: true, writable: true,
      value() { return rangeGeometry(this, true); },
    },
  });
  const prototypes = [
    window.Element?.prototype,
    window.HTMLElement?.prototype,
    window.SVGElement?.prototype,
  ].filter((prototype, index, all) => prototype && all.indexOf(prototype) === index);
  if (!prototypes.length) return;
  for (const prototype of prototypes) {
    Object.defineProperty(prototype, 'getBoundingClientRect', {
      configurable: true,
      writable: true,
      value() { return measuredRect(this, 'getBoundingClientRect'); },
    });
    Object.defineProperty(prototype, 'getClientRects', {
      configurable: true,
      writable: true,
      value() { return measuredClientRects(this); },
    });
  }
  for (const prototype of prototypes) {
    for (const name of NUMBER_PROPERTIES) {
      Object.defineProperty(prototype, name, {
        configurable: true,
        get() { return measuredNumber(this, name); },
      });
    }
  }
}
