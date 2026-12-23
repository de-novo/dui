// ResizeObserver deliveries from measured content boxes.
import { createHash } from 'node:crypto';
import { xpath } from '../dom/xpath.mjs';
import { errors, serializeError } from '../host/errors.mjs';
import { liveResizeEnabled } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';
import { scrollStyleRevision } from '../style/cssom-writes.mjs';
import { measurementBoxFor, recordMeasurementRead, setResizeCallbackBox } from './box-lookups.mjs';
import { bindResizeDelivery } from './live-rectangles.mjs';
import { movedMetrics, rectObject } from './measured-geometry.mjs';
import {
  capturingReadTime, notePendingResize, rectMeasurementAnswer, setCapturingReadTime,
} from './reads.mjs';
import { boxLookups, boxLookupsAligned, layoutMeasurements, priorLookupIndex } from './replay.mjs';
import { movedIntersections } from './reused-layouts.mjs';
import { hasElementScroll, viewportScroll } from './scroll-state.mjs';
import {
  liveDocumentSnapshot, rectangleBytes, requestLayoutSnapshot, snapshotLimit,
} from './snapshot-exchange.mjs';

export let resizeDelivered = false;

export function installResizeObserver() {
  let registration = 0;
  const queued = new Set();
  let requested = false;
  let batch;
  let deliveredFromBatch = false;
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
  const canRequestDelivery = () => !requested && !saved && previousDelivery.size && queued.size && queued.size <= 256;
  const requestedDelivery = (node, key, snapshot, digest, client = false) => {
    if (client && !requested && !saved && queued.size === 1) {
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
  bindResizeDelivery({
    deliveryPossible: () => saved != null || canRequestDelivery(),
    deliveryRectangle: requestedDelivery,
    deliveredRectangle: delivered,
  });
  function invalidateBatch() {
    batch?.observer.disconnect();
    batch = undefined;
  }
  // The layout belongs to this document at this checkpoint. Even a change
  // outside the observed subtree can change a track, selector or containing block.
  function currentBox(node, key) {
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
  function deliverySize(ticket, found) {
    const doc = window.document;
    if (!ticket.element.isConnected || ticket.element.ownerDocument !== doc ||
        hasElementScroll || viewportScroll.x || viewportScroll.y || capturingReadTime) return null;
    if (!requested) {
      requested = true;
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
  class LayoutResizeObserver {
    #observed = new Map();
    #pending = new Set();
    constructor(callback) {
      this.callback = callback;
    }
    observe(element) {
      if (!element || this.#observed.has(element)) return;
      const ticket = { element, id: ++registration };
      this.#observed.set(element, ticket);
      queued.add(ticket);
      this.#pending.add(ticket);
      if (this.#pending.size === 1) {
        const pending = this.#pending;
        queueMicrotask(() => this.#deliver(pending));
      }
    }
    unobserve(element) {
      const ticket = this.#observed.get(element);
      if (!ticket) return;
      saved?.cancelled.add(element);
      queued.delete(ticket);
      if (this.#pending.delete(ticket) && !this.#pending.size) this.#pending = new Set();
      this.#observed.delete(element);
    }
    disconnect() {
      for (const ticket of this.#observed.values()) {
        saved?.cancelled.add(ticket.element);
        queued.delete(ticket);
      }
      this.#observed.clear();
      this.#pending = new Set();
    }
    takeRecords() { return []; }
    #deliver(pending) {
      if (pending !== this.#pending || !pending.size) return;
      // Gather entries before invoking the observer. A callback may write
      // layout or cancel registrations, but cannot change its own entry list.
      this.#pending = new Set();
      const entries = [];
      try {
        // A changed suffix must not mix settled and live sizes in one list.
        const lookups = [];
        let replayDelivery = false;
        for (const ticket of pending) {
          if (layoutMeasurements.lookups[priorLookupIndex]?.deliveryTime) replayDelivery = true;
          const found = measurementBoxFor(ticket.element, true, undefined, ticket.id);
          lookups.push({ ticket, found });
        }
        // A moved target can lose its final box because of the callback
        // itself. Measure the whole delivery at its own checkpoint so that
        // the callback does not disappear on alternating replays.
        const live = liveResizeEnabled && (requested || !boxLookupsAligned || replayDelivery ||
          lookups.some(({ found }) => found.box?.scrollFlow || movedMetrics.has(found.key)));
        for (const { ticket, found } of lookups) {
          const entry = this.#measure(ticket, found, live);
          if (entry) entries.push(entry);
        }
        if (!entries.length) return;
        resizeDelivered = true;
        if (live) {
          deliveredFromBatch = true;
          setResizeCallbackBox(currentBox);
        }
        try {
          this.callback(entries, this);
        } catch (error) {
          errors.push(serializeError(error, { type: 'resize-observer-error' }));
        }
      } finally {
        setResizeCallbackBox(undefined);
        for (const ticket of pending) queued.delete(ticket);
        if (!queued.size) invalidateBatch();
      }
    }
    #measure(ticket, found, live) {
      const { element } = ticket;
      if (live) {
        const resize = deliverySize(ticket, found);
        found.deliveryTime = true;
        // The settled tree cannot explain a lost delivery checkpoint. A
        // subsequent ticket may have been replaced or its snapshot discarded.
        if (!resize && deliveredFromBatch && (!batch || !batch.targets.has(ticket)))
          found.pendingReason = 'delivery-invalidated';
        if (resize && boxLookups[found.lookupIndex]) boxLookups[found.lookupIndex].deliveryTime = true;
        found.box = resize ? { resize } : null;
      }
      // ResizeObserver (§3.4): the content rect's origin is the padding offset, its size
      // the content box; inline boxes report zero sizes. An unproven size
      // cannot produce an observation. A later feedback round can deliver it.
      const resize = found.box?.resize;
      const known = resize && ['contentWidth', 'contentHeight', 'paddingLeft', 'paddingTop', 'borderWidth', 'borderHeight']
        .every((key) => Number.isFinite(resize[key]));
      if (!known) {
        notePendingResize();
        recordMeasurementRead(element, 'ResizeObserver', { ...found, box: null });
        return;
      }
      const contentRect = rectObject(resize.paddingLeft, resize.paddingTop, resize.contentWidth, resize.contentHeight);
      recordMeasurementRead(element, 'ResizeObserver', found, rectMeasurementAnswer(contentRect));
      const borderBoxSize = [{ inlineSize: resize.borderWidth, blockSize: resize.borderHeight }];
      const contentBoxSize = [{ inlineSize: contentRect.width, blockSize: contentRect.height }];
      const devicePixelContentBoxSize = [{
        inlineSize: Math.round(contentRect.width * (window.devicePixelRatio || 1)),
        blockSize: Math.round(contentRect.height * (window.devicePixelRatio || 1)),
      }];
      return { target: element, contentRect, borderBoxSize, contentBoxSize, devicePixelContentBoxSize };
    }
  }
  define('ResizeObserver', LayoutResizeObserver);
}
