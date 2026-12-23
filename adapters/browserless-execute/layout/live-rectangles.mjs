// One live rectangle: the budget, the shared layouts and the request itself.
import { createHash } from 'node:crypto';
import { state } from '../host/artifacts.mjs';
import { window } from '../host/sandbox.mjs';
import { scrollStyleRevision } from '../style/cssom-writes.mjs';
import { virtualNow } from '../time/clock.mjs';
import {
  capturingReadTime, finiteMeasurement, measurementReadCount, setCapturingReadTime,
} from './reads.mjs';
import { layoutMeasurements } from './replay.mjs';
import {
  clearSiblingLayout, clearSweepLayout, equivalentLayout, isElementInvalidated, liveIntersections,
  reuseEquivalentIntersectionBox, saveEquivalentLayout, saveSiblingLayout, saveSweepLayout,
  siblingBatch, sweepBatch, validateEquivalentLayout,
} from './reused-layouts.mjs';
import {
  currentScrollEvidence, hasElementScroll, scrolledElements, viewportScroll,
} from './scroll-state.mjs';
import {
  liveAttributeCount, liveDocumentSnapshot, rectangleBytes, requestLayoutSnapshot,
  snapshotAttributeCount, snapshotDecodedLimit, snapshotLimit,
} from './snapshot-exchange.mjs';

// A settled grid can depend on the answer to an earlier rectangle read.
// Capture only the requested occurrence on a subsequent deterministic pass.
// Never substitute a pre-write box for unrelated reads at the same XPath.
export let readTimeSnapshot;
export function keepReadTimeSnapshot(snapshot) {
  readTimeSnapshot = snapshot;
}

export const rectanglePaths = new Set(layoutMeasurements.rectanglePaths ?? []);

// A previous path only schedules work. The box must belong to the live
// document at this call, even if a new element now owns the path.
export const rectangleLayouts = new Map();
let compactLayouts = layoutMeasurements.compactFeedback === true;
export function limitCompactLayouts(fits) {
  compactLayouts &&= fits;
}
// Once the layout budget is full, a different attribute count rules out
// every recorded document without rebuilding paths, provenance or CSS.
// Equal counts never establish a hit. Only the full digest can do that.
const rectangleAttributeCounts = new Set();
let deliveryPossible;
let rectangleAttempts = 0;
export function spendRectangleAttempt() {
  rectangleAttempts += 1;
  return rectangleAttempts <= 128;
}
// Count denied live requests separately from reads of an unproven box.
// The retry can reach new paths after the original script would have thrown.
export const rectangleMisses = { layoutLimit: 0, noReply: 0, missingBox: 0 };
let deliveryRectangle;
let deliveredRectangle;
export function bindResizeDelivery(hooks) {
  ({ deliveryPossible, deliveryRectangle, deliveredRectangle } = hooks);
}

// Once the requested occurrence (including its companion) has passed
// without capturing a sample, the reservation cannot serve that request.
// Release capacity only, never an answer from another occurrence.
function needsPrewriteSample() {
  const request = layoutMeasurements.readTime;
  if (!request || request.box) return false;
  return !compactLayouts || !!readTimeSnapshot ||
    measurementReadCount < request.index + (request.pair ? 1 : 0);
}
// The shared layouts below answer while their document is untouched.
// Undefined means that none of them decided the read.
function siblingBatchBox(element, key) {
  const batch = siblingBatch;
  if (!batch) return undefined;
  if (batch.parent === element.parentElement && batch.elements.has(element) &&
      batch.revision === scrollStyleRevision && batch.url === window.location.href &&
      batch.x === viewportScroll.x && batch.y === viewportScroll.y && !batch.observer.takeRecords().length) {
    const box = batch.boxes[key];
    return finiteMeasurement(box) && !box.sizeOnly ? box : null;
  }
  clearSiblingLayout();
  return undefined;
}
function sweepBatchBox(element, key) {
  if (!sweepBatch) return undefined;
  if (sweepBatch.observer.takeRecords().length || sweepBatch.revision !== scrollStyleRevision ||
      sweepBatch.url !== window.location.href || sweepBatch.x !== viewportScroll.x || sweepBatch.y !== viewportScroll.y) {
    clearSweepLayout();
    return undefined;
  }
  liveIntersections.shared++;
  const { digest, limited } = sweepBatch;
  // A delivery reply is keyed by both position and object identity.
  // Even a failed lookup may share the budget decision, never a box.
  const box = limited ? deliveredRectangle(element, key, digest) : rectangleLayouts.get(digest)?.[key];
  if (finiteMeasurement(box) && !box.sizeOnly) return box;
  if (limited) liveIntersections.layoutLimit++;
  return null;
}
function equivalentIntersectionBox(element, key) {
  if (!equivalentLayout) return undefined;
  const reused = reuseEquivalentIntersectionBox(element, key);
  if (reused !== undefined) liveIntersections.shared++;
  return reused;
}
function equivalentPageExtent(element, key) {
  if (!equivalentLayout) return undefined;
  const state = validateEquivalentLayout();
  if (state && !state.invalidatedSubtrees.size && state.elements.get(element) === key && !isElementInvalidated(state, element)) {
    const extent = state.boxes[key]?.pageExtent;
    if (Number.isFinite(extent)) return extent;
  }
  return undefined;
}
function sharedLayoutAnswer(element, key, purpose) {
  if (purpose === 'siblings') return siblingBatchBox(element, key);
  if (purpose === 'extent') return equivalentPageExtent(element, key);
  if (purpose !== 'intersection') return undefined;
  const swept = sweepBatchBox(element, key);
  return swept === undefined ? equivalentIntersectionBox(element, key) : swept;
}
function insideUnprovenScroll(element) {
  for (let p = element.parentElement; p; p = p.parentElement) {
    if (scrolledElements.has(p) && (p.scrollLeft || p.scrollTop) && !currentScrollEvidence(p)) return true;
  }
  return false;
}
// The bytes one live layout sends to the host.
function layoutRequest(snapshot, bytes, key, purpose) {
  // A live answer may have unlocked a new call site. Carry its path as
  // reply priority only. It must not change the document digest, and
  // a repeated read of this document cannot spend a second layout.
  const dependent = purpose === 'clientSize' || layoutMeasurements.followRectangleReads &&
    rectanglePaths.has(key) && !layoutMeasurements.rectanglePaths?.includes(key);
  // Timing is reply metadata only. It never earns another layout for a digest.
  const initialIntersection = purpose === 'intersection' && state.virtualClock === true && virtualNow === 0;
  return dependent || initialIntersection ? rectangleBytes({
    ...snapshot, ...(dependent ? { rectanglePath: key } : {}),
    ...(initialIntersection ? { initialIntersection: true } : {}),
  }) : bytes;
}
// The answer a reply holds for one read, or null when it proves nothing for it.
function replyAnswer(reply, key, purpose) {
  const box = reply?.[key];
  if (retriesRead(purpose) && (!finiteMeasurement(box) || box.sizeOnly)) {
    if (reply) rectangleMisses.missingBox++;
    else rectangleMisses.noReply++;
  }
  if (purpose === 'clientSize' && box?.sizeOnly && Number.isFinite(box.clientWidth)) return box;
  if (purpose === 'extent') return Number.isFinite(box?.pageExtent) ? box.pageExtent : null;
  return finiteMeasurement(box) && !box.sizeOnly ? box : null;
}
const retriesRead = purpose => layoutMeasurements.followRectangleReads && purpose === 'rectangle';
function measureLiveDocument(element, key, purpose) {
  const doc = window.document;
  const observation = purpose === 'intersection';
  const retryRead = retriesRead(purpose);
  if (snapshotLimit(doc)) return null;
  const sampling = needsPrewriteSample();
  // Preserve the four-frame sampling pass and six-frame retry. A failed
  // dimension write may need a longer chain of small exact documents.
  const extended = compactLayouts && (purpose === 'rectangle' || purpose === 'clientSize') && !sampling;
  let full = rectangleLayouts.size >= (sampling ? 4 : extended ? 12 : 6);
  if ((observation || retryRead) && full && !deliveryPossible() &&
      !rectangleAttributeCounts.has(liveAttributeCount(doc))) {
    // A negative match is valid for this call only. A later script may
    // restore a previous document and must still get a fresh digest check.
    if (observation) {
      saveSweepLayout(doc, null, true);
      liveIntersections.layoutLimit++;
      liveIntersections.skippedSerialization = (liveIntersections.skippedSerialization ?? 0) + 1;
    } else {
      rectangleMisses.layoutLimit++;
    }
    return null;
  }
  const snapshot = liveDocumentSnapshot(doc);
  const bytes = rectangleBytes(snapshot);
  const size = Buffer.byteLength(bytes);
  if (size > snapshotDecodedLimit) return null;
  if (size > 524288 && rectangleLayouts.size >= 6) full = true;
  const digest = createHash('sha256').update(bytes).digest('hex');
  // A queued observer for this exact element can share its live request.
  // Delivery still rechecks the document digest and registration identity.
  if (purpose === 'clientSize' && compactLayouts && !sampling && !rectangleLayouts.has(digest)) {
    const shared = deliveryRectangle(element, key, snapshot, digest, true);
    if (shared?.sizeOnly && Number.isFinite(shared.clientWidth)) return shared;
  }
  // Resize delivery may already have measured this exact document.
  // Check both the digest and element identity before spending a layout.
  if (observation && !rectangleLayouts.has(digest)) {
    const delivered = deliveredRectangle(element, key, digest);
    if (finiteMeasurement(delivered) && !delivered.sizeOnly) return delivered;
  }
  if (!rectangleLayouts.has(digest)) {
    if (full) {
      if (purpose === 'extent') return null;
      const box = sampling ? null : deliveryRectangle(element, key, snapshot, digest);
      if (observation) saveSweepLayout(doc, digest, true);
      if (finiteMeasurement(box) && !box.sizeOnly) return box;
      if (observation) liveIntersections.layoutLimit++;
      if (retryRead) rectangleMisses.layoutLimit++;
      return null;
    }
    // Reserve two layouts for branches reached after pre-write sampling.
    // Count failed exchanges against the frame limit too.
    limitCompactLayouts(size <= 524288);
    rectangleAttributeCounts.add(snapshotAttributeCount(snapshot.tree));
    rectangleLayouts.set(digest, null);
    rectangleLayouts.set(digest, requestLayoutSnapshot(layoutRequest(snapshot, bytes, key, purpose)));
  }
  const reply = rectangleLayouts.get(digest);
  if (purpose === 'siblings') saveSiblingLayout(doc, element.parentElement, reply);
  if (observation) saveSweepLayout(doc, digest, false);
  if ((observation || purpose === 'extent') && reply) saveEquivalentLayout(doc, digest, reply);
  return replyAnswer(reply, key, purpose);
}
export function currentRectangle(element, key, purpose = 'rectangle') {
  const flowRead = purpose === 'flow';
  const observation = purpose === 'intersection';
  const doc = window.document;
  if (!element.isConnected || element.ownerDocument !== doc || element.getRootNode() !== doc ||
      (hasElementScroll && !flowRead && !observation) ||
      (!observation && purpose !== 'siblings' && (viewportScroll.x || viewportScroll.y)) || capturingReadTime) return null;
  const shared = sharedLayoutAnswer(element, key, purpose);
  if (shared !== undefined) return shared;
  if (!spendRectangleAttempt()) {
    if (observation) liveIntersections.attemptLimit++;
    return null;
  }
  if (observation) liveIntersections.snapshots++;
  if ((flowRead || observation) && hasElementScroll && insideUnprovenScroll(element)) return null;
  try {
    setCapturingReadTime(true);
    return measureLiveDocument(element, key, purpose);
  } catch {
    return null;
  } finally {
    setCapturingReadTime(false);
  }
}
