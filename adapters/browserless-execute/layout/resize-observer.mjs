// ResizeObserver deliveries from measured content boxes.
import { errors, serializeError } from '../host/errors.mjs';
import { liveResizeEnabled } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';
import { measurementBoxFor, recordMeasurementRead, setResizeCallbackBox } from './box-lookups.mjs';
import { movedMetrics, rectObject } from './measured-geometry.mjs';
import { notePendingResize, rectMeasurementAnswer } from './reads.mjs';
import { boxLookups, boxLookupsAligned, layoutMeasurements, priorLookupIndex } from './replay.mjs';
import {
  cancelRegistration, currentBox, deliveryRequested, deliverySize, finishDelivery,
  installResizeDelivery, outsideBatch, queueRegistration,
} from './resize-delivery.mjs';

export let resizeDelivered = false;
let deliveredFromBatch = false;

class LayoutResizeObserver {
  #observed = new Map();
  #pending = new Set();
  constructor(callback) {
    this.callback = callback;
  }
  observe(element) {
    if (!element || this.#observed.has(element)) return;
    const ticket = queueRegistration(element);
    this.#observed.set(element, ticket);
    this.#pending.add(ticket);
    if (this.#pending.size === 1) {
      const pending = this.#pending;
      queueMicrotask(() => this.#deliver(pending));
    }
  }
  unobserve(element) {
    const ticket = this.#observed.get(element);
    if (!ticket) return;
    cancelRegistration(ticket);
    if (this.#pending.delete(ticket) && !this.#pending.size) this.#pending = new Set();
    this.#observed.delete(element);
  }
  disconnect() {
    for (const ticket of this.#observed.values()) cancelRegistration(ticket);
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
      const live = liveResizeEnabled && (deliveryRequested || !boxLookupsAligned || replayDelivery ||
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
      finishDelivery(pending);
    }
  }
  #measure(ticket, found, live) {
    const { element } = ticket;
    if (live) {
      const resize = deliverySize(ticket, found);
      found.deliveryTime = true;
      // The settled tree cannot explain a lost delivery checkpoint. A
      // subsequent ticket may have been replaced or its snapshot discarded.
      if (!resize && deliveredFromBatch && outsideBatch(ticket))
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
export function installResizeObserver() {
  installResizeDelivery();
  define('ResizeObserver', LayoutResizeObserver);
}
