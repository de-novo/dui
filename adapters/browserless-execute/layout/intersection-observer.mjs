// IntersectionObserver entries from measured boxes.
import { state } from '../host/artifacts.mjs';
import { errors, serializeError } from '../host/errors.mjs';
import { height, liveResizeEnabled, width } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';
import { virtualNow } from '../time/clock.mjs';
import { measurementBoxFor, recordMeasurementRead } from './box-lookups.mjs';
import { currentRectangle } from './live-rectangles.mjs';
import { rectObject, transformNeedsVisualRect } from './measured-geometry.mjs';
import { rectMeasurementAnswer } from './reads.mjs';
import { boxLookups } from './replay.mjs';
import { resizeDelivered } from './resize-observer.mjs';
import {
  checkingSweep, clearSweepLayout, liveIntersections, movedIntersections, setCheckingSweep,
} from './reused-layouts.mjs';
import { elementScrollOffset, viewportScroll } from './scroll-state.mjs';

function intersectionRectFor(element, api) {
  let found = measurementBoxFor(element);
  const lookup = boxLookups[found.lookupIndex];
  // An earlier resize callback may invalidate the settled box even
  // before the first intersection notification could be delivered.
  if (lookup && api === 'IntersectionObserver' && resizeDelivered) lookup.afterResize = true;
  if (liveResizeEnabled && api === 'IntersectionObserver' && movedIntersections.has(found.key) &&
      !found.disconnected && !found.deliveryTime && !found.flowRead) {
    // A moved observer must not borrow a settled sibling's coordinates.
    // A fixed or sticky ancestor can break the document-to-viewport offset.
    const current = currentRectangle(element, found.key, 'intersection');
    let box = (viewportScroll.x || viewportScroll.y) && current?.viewportAnchored ? null : current;
    // Never promote a clock-origin sample into the shared rectangle cache.
    if (box?.initialVisual && state.virtualClock === true && virtualNow === 0 &&
        box.initialVisual.length === 4 && box.initialVisual.every(Number.isFinite)) {
      const [visualX, visualY, visualWidth, visualHeight] = box.initialVisual;
      box = { ...box, visualStatus: 'known', visualRectRequired: true,
        visualX, visualY, visualWidth, visualHeight };
    }
    found = { ...found, box, readTime: box ? true : undefined };
    if (lookup) lookup.metricAtRead = [api, null];
  }
  if (found.box?.hidden) {
    // A proven display:none subtree has no layout box, so it cannot intersect any root.
    // Keep the read proven instead of conflating it with an unknown layout box.
    const rect = rectObject(0, 0, 0, 0);
    rect.displayNone = true;
    recordMeasurementRead(element, api, found, rectMeasurementAnswer(rect));
    return rect;
  }
  const useVisual = found.box && (transformNeedsVisualRect(element) || found.box.visualRectRequired === true);
  const offset = elementScrollOffset(element);
  const box = !offset || (useVisual && found.box.visualStatus === 'unresolved') ? null : found.box;
  if (!box) {
    recordMeasurementRead(element, api, { ...found, box });
    return null;
  }
  const visual = useVisual && box.visualStatus !== 'unresolved';
  const rect = rectObject(
    (visual ? (box.visualX ?? box.x) : box.x) - viewportScroll.x - offset.x,
    (visual ? (box.visualY ?? box.y) : box.y) - viewportScroll.y - offset.y,
    visual ? (box.visualWidth ?? box.width) : box.width,
    visual ? (box.visualHeight ?? box.height) : box.height,
  );
  // The intersection callback itself can also move or replace a target.
  if (lookup && api === 'IntersectionObserver') lookup.intersection = true;
  const answer = rectMeasurementAnswer(rect);
  if (lookup && found.readTime) lookup.metricAtRead = [api, answer];
  recordMeasurementRead(element, api, { ...found, box }, answer);
  return rect;
}
function parseIntersectionMargin(text, rootRect) {
  const raw = String(text ?? '0px').trim() || '0px';
  const parts = raw.split(/\s+/);
  if (parts.length < 1 || parts.length > 4) return null;
  const values = [];
  for (const part of parts) {
    const match = /^(-?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+))(px|%)$/.exec(part);
    if (!match) return null;
    values.push({ value: Number(match[1]), unit: match[2] });
  }
  const expanded = [
    values[0],
    values[1] ?? values[0],
    values[2] ?? values[0],
    values[3] ?? values[1] ?? values[0],
  ];
  const resolved = expanded.map((entry, index) => {
    if (entry.unit === 'px') return entry.value;
    const basis = index % 2 === 0 ? rootRect.height : rootRect.width;
    return (entry.value / 100) * basis;
  });
  return { top: resolved[0], right: resolved[1], bottom: resolved[2], left: resolved[3] };
}
function rectangleIntersection(target, root) {
  const left = Math.max(target.left, root.left);
  const top = Math.max(target.top, root.top);
  const right = Math.min(target.right, root.right);
  const bottom = Math.min(target.bottom, root.bottom);
  const widthValue = right - left;
  const heightValue = bottom - top;
  if (widthValue < 0 || heightValue < 0) return rectObject(0, 0, 0, 0);
  return rectObject(left, top, Math.max(0, widthValue), Math.max(0, heightValue));
}
export function computeIntersection(element, root, rootMargin, api) {
  const targetRect = intersectionRectFor(element, api);
  if (!targetRect) return { status: 'unknown', reason: 'target' };
  let rootRect;
  if (root && root.nodeType === 1 && root !== window.document.documentElement) {
    rootRect = intersectionRectFor(root, `${api}:root`);
  } else {
    rootRect = rectObject(0, 0, width, height);
  }
  if (!rootRect) return { status: 'unknown', reason: 'root' };
  const margin = parseIntersectionMargin(rootMargin, rootRect);
  if (!margin) return { status: 'unknown', reason: 'margin' };
  const expandedRoot = rectObject(
    rootRect.x - margin.left,
    rootRect.y - margin.top,
    rootRect.width + margin.left + margin.right,
    rootRect.height + margin.top + margin.bottom,
  );
  if (targetRect.displayNone) {
    return {
      status: 'not-intersecting',
      targetRect,
      rootRect: expandedRoot,
      intersectionRect: rectObject(0, 0, 0, 0),
      intersectionRatio: 0,
      isIntersecting: false,
    };
  }
  const intersectionRect = rectangleIntersection(targetRect, expandedRoot);
  const targetArea = targetRect.width * targetRect.height;
  const intersectionArea = intersectionRect.width * intersectionRect.height;
  const edgeIntersecting = intersectionRect.width >= 0 && intersectionRect.height >= 0
    && targetRect.left <= expandedRoot.right && targetRect.right >= expandedRoot.left
    && targetRect.top <= expandedRoot.bottom && targetRect.bottom >= expandedRoot.top;
  const intersectionRatio = targetArea > 0 ? Math.min(1, intersectionArea / targetArea) : (edgeIntersecting ? 1 : 0);
  return {
    status: edgeIntersecting ? 'intersecting' : 'not-intersecting',
    targetRect,
    rootRect: expandedRoot,
    intersectionRect,
    intersectionRatio,
    isIntersecting: edgeIntersecting,
  };
}
// A scroll sweep can revisit one target many times. Count by DOM identity,
// including across registrations and past the diagnostic row limit. Weak
// membership never holds a removed target alive or publishes its identity.
const knownIntersections = new WeakSet();
const unknownIntersections = new WeakSet();
const intersectionCounts = { callbacks: 0, deliveredEntries: 0, checks: 0, targets: 0, unknownChecks: 0, unknownTargets: 0, mixedTargets: 0 };
const unknownByReason = { target: 0, root: 0, margin: 0 };

function recordIntersectionCheck(element, result) {
  intersectionCounts.checks++;
  const unknown = result.status === 'unknown';
  if (unknown) {
    intersectionCounts.unknownChecks++;
    unknownByReason[result.reason]++;
  }
  const current = unknown ? unknownIntersections : knownIntersections;
  if (current.has(element)) return;
  current.add(element);
  if (unknown) intersectionCounts.unknownTargets++;
  if ((unknown ? knownIntersections : unknownIntersections).has(element)) intersectionCounts.mixedTargets++;
  else intersectionCounts.targets++;
}

export function intersectionEvidence() {
  if (!intersectionCounts.checks) return undefined;
  const evidence = { ...intersectionCounts, unknownByReason: { ...unknownByReason } };
  if (liveIntersections.snapshots || liveIntersections.shared || liveIntersections.attemptLimit) evidence.liveLayout = { ...liveIntersections };
  return evidence;
}

export const intersectionObservers = new Set();
export function deliverIntersections(pending) {
  clearSweepLayout();
  const previous = checkingSweep;
  setCheckingSweep(true);
  try {
    for (const [observer, registrations] of pending) observer.deliver(registrations);
  } finally {
    clearSweepLayout();
    setCheckingSweep(previous);
  }
}
class LayoutIntersectionObserver {
  #pending = new Map();
  constructor(callback, options = {}) {
    this.callback = callback;
    this.root = options?.root ?? null;
    this.rootMargin = options?.rootMargin ?? '0px';
    const input = options?.threshold;
    const thresholds = (Array.isArray(input) ? input : [input === undefined ? 0 : input]).map(Number);
    if (thresholds.some(value => !Number.isFinite(value))) throw new TypeError('Invalid intersection threshold');
    if (thresholds.some(value => value < 0 || value > 1)) throw new RangeError('Intersection threshold outside [0, 1]');
    if (!thresholds.length) thresholds.push(0);
    this.thresholds = Object.freeze(thresholds.sort((a, b) => a - b));
    this.observed = new Map();
    // The viewport sweep also drives scroll listeners when there are no
    // active targets. Keep the observer enrolled until explicit disconnect.
    intersectionObservers.add(this);
  }
  observe(element) {
    if (!element || this.observed.has(element)) return;
    // A registration owns its pending delivery and threshold history.
    // Reobserving the same element cannot reactivate a cancelled callback.
    const ticket = {};
    this.observed.set(element, ticket);
    intersectionObservers.add(this);
    const pending = this.#pending;
    pending.set(element, ticket);
    if (pending.size === 1) {
      queueMicrotask(() => {
        if (pending !== this.#pending) return;
        this.#pending = new Map();
        deliverIntersections([[this, pending]]);
      });
    }
  }
  unobserve(element) {
    this.observed.delete(element);
    if (this.#pending.delete(element) && !this.#pending.size) this.#pending = new Map();
  }
  disconnect() {
    this.observed.clear();
    this.#pending = new Map();
    intersectionObservers.delete(this);
  }
  takeRecords() { return []; }
  deliver(registrations) {
    // Capture a single ordered list before the callback can change the DOM.
    // Each subsequent observer or nested scroll gets a fresh layout decision.
    const entries = [];
    for (const [element, ticket] of registrations) {
      const entry = this.#check(element, ticket);
      if (entry) entries.push(entry);
    }
    if (!entries.length) return;
    // Even writes invisible to mutation records (such as a control value)
    // can change another observer's layout. Never share across app code.
    clearSweepLayout();
    const previous = checkingSweep;
    setCheckingSweep(false);
    try {
      intersectionCounts.callbacks++;
      intersectionCounts.deliveredEntries += entries.length;
      this.callback(entries, this);
    } catch (error) {
      errors.push(serializeError(error, { type: 'intersection-observer-error' }));
    } finally {
      setCheckingSweep(previous);
    }
  }
  #check(element, ticket) {
    if (this.observed.get(element) !== ticket) return;
    const result = computeIntersection(element, this.root, this.rootMargin, 'IntersectionObserver');
    recordIntersectionCheck(element, result);
    if (result.status === 'unknown') return;
    const isIntersecting = result.isIntersecting;
    // The first threshold strictly above the ratio identifies its interval.
    // Keep edge contact separate, even when the intersection has zero area.
    let low = 0;
    let high = this.thresholds.length;
    while (low < high) {
      const mid = Math.floor((low + high) / 2);
      if (this.thresholds[mid] <= result.intersectionRatio) low = mid + 1;
      else high = mid;
    }
    if (ticket.thresholdIndex === low && ticket.isIntersecting === isIntersecting) return;
    ticket.thresholdIndex = low;
    ticket.isIntersecting = isIntersecting;
    return {
      time: 0,
      target: element,
      boundingClientRect: result.targetRect,
      rootBounds: result.rootRect,
      intersectionRect: result.intersectionRect,
      intersectionRatio: result.intersectionRatio,
      isIntersecting,
    };
  }
}
export function installIntersectionObserver() {
  define('IntersectionObserver', LayoutIntersectionObserver);
}
