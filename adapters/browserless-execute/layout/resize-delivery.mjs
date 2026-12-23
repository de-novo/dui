// The one live layout that a resize delivery checkpoint may share between its registrations.
import { createHash } from 'node:crypto';
import { xpath } from '../dom/xpath.mjs';
import { window } from '../host/sandbox.mjs';
import { scrollStyleRevision } from '../style/cssom-writes.mjs';
import { bindResizeDelivery } from './live-rectangles.mjs';
import { capturingReadTime, setCapturingReadTime } from './reads.mjs';
import { layoutMeasurements } from './replay.mjs';
import { movedIntersections } from './reused-layouts.mjs';
import { hasElementScroll, viewportScroll } from './scroll-state.mjs';
import {
  liveDocumentSnapshot, rectangleBytes, requestLayoutSnapshot, snapshotLimit,
} from './snapshot-exchange.mjs';

let registration = 0;
// Registrations whose first observation has not been delivered.
const queued = new Set();
export let deliveryRequested = false;
let batch;
// A replay can exhaust its six rectangle layouts just before an observer
// checkpoint. Share the single observer request, never an observation. The
// prior registrations only schedule geometry for paths that may be needed.
const previousDelivery = new Map(layoutMeasurements.lookups
  .filter(row => row?.deliveryTime && row.registration)
  .map(row => [row.registration, row.xpath]));
let saved;
function connectedTargets(doc) {
  const targets = new Map();
  for (const entry of queued) {
    if (entry.element.isConnected && entry.element.ownerDocument === doc)
      targets.set(entry, xpath(entry.element));
  }
  return targets;
}
function requestDelivery(snapshot, paths, digest) {
  const elements = window.document.getElementsByTagName('*');
  const positions = new WeakMap();
  for (let i = 0; i < elements.length; i++) positions.set(elements[i], i);
  // Reserve the frame even on a failed exchange. Retain no DOM references.
  saved = { digest, positions, tickets: new WeakSet(queued), cancelled: new WeakSet(), registration };
  saved.boxes = requestLayoutSnapshot(JSON.stringify({ targets: [...paths], ...snapshot }), saved);
}
function sameElement(node) {
  // A byte-identical replacement or a swap of identical siblings must not
  // inherit geometry merely because the serialized document still matches.
  const index = saved.positions.get(node);
  return index !== undefined && window.document.getElementsByTagName('*')[index] === node;
}
const delivered = (node, key, digest) =>
  saved?.digest === digest && sameElement(node) ? saved.boxes?.[key] : null;
const canRequestDelivery = () => !deliveryRequested && !saved && previousDelivery.size && queued.size && queued.size <= 256;
const requestedDelivery = (node, key, snapshot, digest, client = false) => {
  if (client && !deliveryRequested && !saved && queued.size === 1) {
    const [ticket] = queued;
    if (ticket.element === node && layoutMeasurements.lookups.some(row =>
        row?.registration === ticket.id && row.xpath === key)) {
      requestDelivery(snapshot, new Set([key]), digest);
    }
  }
  if (!client && canRequestDelivery()) {
    const targets = connectedTargets(window.document);
    if (!targets.size || targets.size !== queued.size) return null;
    for (const [entry, path] of targets) {
      if (previousDelivery.get(entry.id) !== path) return null;
    }
    const paths = new Set(targets.values());
    for (const [id, path] of previousDelivery) {
      if (id > registration) paths.add(path);
    }
    if (paths.size > 256) return null;
    requestDelivery(snapshot, paths, digest);
  }
  return delivered(node, key, digest);
};
function invalidateBatch() {
  batch?.observer.disconnect();
  batch = undefined;
}
// The layout belongs to this document at this checkpoint. Even a change
// outside the observed subtree can change a track, selector or containing block.
export function currentBox(node, key) {
  if (!batch || batch.observer.takeRecords().length || batch.revision !== scrollStyleRevision ||
      batch.url !== window.location.href || hasElementScroll || viewportScroll.x || viewportScroll.y) {
    invalidateBatch();
    return null;
  }
  return batch.elements.has(node) && node.isConnected ? batch.boxes?.[key] : null;
}
// Admission failures belong to the registrations at this checkpoint.
// A later observer or a replacement ticket cannot inherit that diagnosis.
let rejected;
export function deliverySize(ticket, found) {
  const doc = window.document;
  if (!ticket.element.isConnected || ticket.element.ownerDocument !== doc ||
      hasElementScroll || viewportScroll.x || viewportScroll.y || capturingReadTime) return null;
  if (!deliveryRequested) {
    deliveryRequested = true;
    const reason = queued.size > 256 ? 'delivery-registration-limit' : snapshotLimit(doc);
    if (reason) {
      rejected = { reason, through: registration };
      found.pendingReason = reason;
      return null;
    }
    const targets = connectedTargets(doc);
    const observer = new window.MutationObserver(invalidateBatch);
    observer.observe(doc, { subtree: true, childList: true, attributes: true, characterData: true });
    batch = {
      targets, observer, revision: scrollStyleRevision, url: window.location.href,
      elements: new WeakSet(doc.getElementsByTagName('*')),
    };
    try {
      setCapturingReadTime(true);
      const snapshot = liveDocumentSnapshot(doc);
      if (snapshot.settledUrl !== batch.url) return null;
      if (saved) {
        // Revalidate at the real checkpoint, after all synchronous writes.
        // A later registration must independently match its planned path.
        const digest = createHash('sha256').update(rectangleBytes(snapshot)).digest('hex');
        if (saved.digest === digest) {
          for (const [entry, path] of targets) {
            const planned = entry.id > saved.registration && !saved.cancelled.has(entry.element) &&
              previousDelivery.get(entry.id) === path;
            if ((!saved.tickets.has(entry) && !planned) || !sameElement(entry.element))
              targets.delete(entry);
          }
          batch.boxes = saved.boxes;
          batch.pendingReason = saved.pendingReason;
        }
      } else if (movedIntersections.size) {
        requestDelivery(snapshot, new Set(targets.values()), createHash('sha256').update(rectangleBytes(snapshot)).digest('hex'));
        batch.boxes = saved.boxes;
        batch.pendingReason = saved.pendingReason;
      } else {
        batch.boxes = requestLayoutSnapshot(JSON.stringify({ targets: [...new Set(targets.values())], ...snapshot }), batch);
      }
    } catch {
      invalidateBatch();
    } finally {
      setCapturingReadTime(false);
    }
  }
  if (rejected && ticket.id <= rejected.through) found.pendingReason = rejected.reason;
  const path = batch?.targets.get(ticket);
  if (!path || path !== xpath(ticket.element)) return null;
  const box = currentBox(ticket.element, path);
  if (batch?.pendingReason) found.pendingReason = batch.pendingReason;
  return box?.resize;
}
export function queueRegistration(element) {
  const ticket = { element, id: ++registration };
  queued.add(ticket);
  return ticket;
}
export function cancelRegistration(ticket) {
  saved?.cancelled.add(ticket.element);
  queued.delete(ticket);
}
export function finishDelivery(tickets) {
  for (const ticket of tickets) queued.delete(ticket);
  if (!queued.size) invalidateBatch();
}
export const outsideBatch = ticket => !batch || !batch.targets.has(ticket);
export function installResizeDelivery() {
  bindResizeDelivery({
    deliveryPossible: () => saved != null || canRequestDelivery(),
    deliveryRectangle: requestedDelivery,
    deliveredRectangle: delivered,
  });
}
