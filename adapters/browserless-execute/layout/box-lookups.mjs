// Which box answers a read of an element, in replay order.
import { hostObserver } from '../host/observers.mts';
import { xpath } from '../host/paths.mts';
import { liveResizeEnabled } from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { scrollStyleRevision } from '../style/cssom-writes.mjs';
import { currentRectangle } from './live-rectangles.mjs';
import {
  countMeasurementRead, finiteMeasurement, measurementReadCount, sampleMeasurementRead,
} from './reads.mjs';
import {
  advancePriorLookup, boxLookups, boxLookupsAligned, endLookupAlignment, keepLookup,
  layoutMeasurements, priorLookupIndex, takeLookupIndex, unsafeFallbackPaths,
} from './replay.mjs';
import { hasElementScroll, viewportScroll } from './scroll-state.mjs';

const measuredRectPaths = new Set();
let repeatedRects = new WeakMap();
let pendingRepeat;
let rectObserver;
function invalidateRepeatedRects() {
  repeatedRects = new WeakMap();
}
function currentRepeat(row) {
  return row && row.revision === scrollStyleRevision && row.url === window.location.href &&
    !hasElementScroll && !viewportScroll.x && !viewportScroll.y;
}
// CSSOM View gives an ordinary disconnected HTML element no associated box.
// Check the live node before requesting any geometry. A later insertion must
// never change this answer. Keep a cursor entry to detect changed read order.
export const nodeConnected = Object.getOwnPropertyDescriptor(window.Node.prototype, 'isConnected').get;
export const nodeDocument = Object.getOwnPropertyDescriptor(window.Node.prototype, 'ownerDocument').get;

export const nodeRoot = window.Node.prototype.getRootNode;
function disconnectedHtml(element) {
  return element instanceof window.HTMLElement && !nodeConnected.call(element) &&
    nodeDocument.call(element) === window.document &&
    !(nodeRoot.call(element) instanceof window.ShadowRoot);
}
export function measurementBoxFor(element, allowSizeOnly = false, readApi, registration) {
  const rectApi = readApi === 'getBoundingClientRect' || readApi === 'getClientRects' ? readApi : undefined;
  const disconnected = readApi && disconnectedHtml(element) ? true : undefined;
  const key = xpath(element);
  const index = takeLookupIndex();
  keepLookup(index, { element, xpath: key, registration, disconnected });
  let boxKey = key;
  const prior = layoutMeasurements.lookups[priorLookupIndex];
  // Keep the output index separate from the replay cursor. Do not skip any
  // occurrence involved in the pre-write snapshot or its companion read.
  if (rectObserver?.takeRecords().length) invalidateRepeatedRects();
  if (pendingRepeat && (pendingRepeat.cache !== repeatedRects || !currentRepeat(pendingRepeat.row))) {
    unsafeFallbackPaths.add(key);
    endLookupAlignment();
  }
  pendingRepeat = undefined;
  const repeatable = rectApi && boxLookupsAligned && prior && boxLookups[index] &&
    element.isConnected && !hasElementScroll && !viewportScroll.x && !viewportScroll.y &&
    measurementReadCount > (layoutMeasurements.readTime?.index ?? -1);
  if (boxLookupsAligned && prior && prior.xpath === key && prior.disconnected === disconnected &&
      (!liveResizeEnabled || prior.registration === registration)) {
    advancePriorLookup();
    boxKey = typeof prior.settledXpath === 'string' ? prior.settledXpath : null;
  } else {
    const same = repeatable && repeatedRects.get(element);
    if (currentRepeat(same) && same.key === key && same.api === rectApi) {
      pendingRepeat = { cache: repeatedRects, row: same };
      return { key, box: same.box, lookupIndex: index, repeatOf: same.read };
    }
    // A rejected repeat must not recover the same stale geometry through a
    // raw path, even if the old node stayed at that path in the prior run.
    if (boxLookupsAligned && rectApi && measuredRectPaths.has(key)) unsafeFallbackPaths.add(key);
    endLookupAlignment();
    rectObserver?.disconnect();
    rectObserver = undefined;
    if (unsafeFallbackPaths.has(key) || !element.isConnected) boxKey = null;
  }
  if (disconnected) return { key, box: { hidden: true }, disconnected, lookupIndex: index };
  if (resizeCallbackBox) {
    const box = resizeCallbackBox(element, key);
    const usable = box?.sizeOnly ? allowSizeOnly : finiteMeasurement(box);
    return { key, box: usable ? box : null, lookupIndex: index, deliveryTime: true };
  }
  const box = boxKey === null ? null : layoutMeasurements.boxes[boxKey];
  // A settled scroll flow only schedules a check. Content may still be
  // inserted or resized between this operation and settle. Use the same
  // bounded document exchange as live rectangle reads, never a stale limit.
  if (box?.scrollFlow && registration === undefined) {
    const live = liveResizeEnabled && currentRectangle(element, key, 'flow');
    return { key, box: live?.scrollFlow ? live : null, lookupIndex: index, flowRead: true };
  }
  // Only aligned lookups may carry independent border dimensions. The
  // rectangle itself remains unknown for diagnostics and repeated reads.
  const rectSize = box?.sizeOnly === true && boxLookupsAligned &&
    readApi === 'getBoundingClientRect' ? box.rectSize : undefined;
  const usable = box?.sizeOnly === true ? allowSizeOnly && boxLookupsAligned : finiteMeasurement(box);
  return { key, box: usable ? box : null, rectSize, lookupIndex: index, repeatable: repeatable && boxLookupsAligned };
}
function rememberRectangle(element, api, found) {
  const { key, box } = found;
  if (found.repeatable && box && !found.readTime && !box.sizeOnly && !box.hidden && !box.inline) {
    if (!rectObserver) {
      rectObserver = hostObserver(window, invalidateRepeatedRects);
      rectObserver.observe(window.document, {
        subtree: true, attributes: true, childList: true, characterData: true,
      });
    }
    measuredRectPaths.add(key);
    repeatedRects.set(element, {
      key, box, api, read: measurementReadCount, revision: scrollStyleRevision, url: window.location.href,
    });
  }
}
/** The lookups by their number; nothing for one that is forgotten. */
export function settledBoxLookups() {
  return Array.from(boxLookups, row => row ? settledLookup(row) : null);
}
function settledLookup({ element, xpath: readXpath, registration, disconnected,
  deliveryTime, measuredAtRead, metricAtRead, intersection, afterResize, textRun }) {
  const settledXpath = element?.isConnected ? xpath(element) : null;
  return {
    disconnected, registration, deliveryTime, measuredAtRead, metricAtRead, textRun,
    // A removed target with no delivered observation cannot have
    // invalidated its own final box. Do not retry those pending reads.
    intersection: settledXpath !== readXpath && (intersection || (afterResize && settledXpath !== null)) || undefined,
    xpath: readXpath, settledXpath,
  };
}

export function recordMeasurementRead(element, api, found, answer) {
  countMeasurementRead();
  rememberRectangle(element, api, found);
  sampleMeasurementRead(element, api, found, answer);
}

// One synchronous exchange per replay. Only the host worker owns the pipe.
// Ordinary measurements and final output never use this frame.
let resizeCallbackBox;
export function setResizeCallbackBox(measure) {
  resizeCallbackBox = measure;
}
