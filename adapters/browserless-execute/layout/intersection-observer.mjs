// IntersectionObserver entries from measured boxes.
import { state } from '../host/artifacts.mjs';
import { recordThrown } from '../host/error-handles.mts';
import { height, liveResizeEnabled, width } from '../host/options.mts';
import { define, recordMissingBrowserApi, window } from '../host/sandbox.mjs';
import { virtualNow } from '../time/instant-host.mts';
import { measurementBoxFor, nodeDocument, recordMeasurementRead } from './box-lookups.mjs';
import { imageMargin, measuredIntersection, observerInterface } from './intersection-options.mts';
import { currentRectangle } from './live-rectangles.mjs';
import { rectObject, transformNeedsVisualRect } from './measured-geometry.mjs';
import { rectMeasurementAnswer } from './reads.mjs';
import { boxLookups } from './replay.mjs';
import { resizeDelivered } from './resize-observer.mjs';
import {
  checkingSweep, clearSweepLayout, liveIntersections, movedIntersections, setCheckingSweep,
} from './reused-layouts.mjs';
import { elementScrollOffset, viewportScroll } from './scroll-state.mjs';

const contains = window.Node.prototype.contains;

function intersectionRectFor(element, api, client) {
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
    if (box?.initialVisual && state.virtualClock === true && virtualNow() === 0 &&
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
  if (client && !visual) client.box = box;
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
export function computeIntersection(element, root, margin, api) {
  // A frame can have the same XPath as a measured top-level node.
  if (nodeDocument.call(element) !== window.document) return { status: 'unknown', reason: 'target' };
  const targetRect = intersectionRectFor(element, api);
  if (!targetRect) return { status: 'unknown', reason: 'target' };
  const viewport = !root || root === window.document;
  // Overlapping border boxes cannot establish a containing-block chain.
  if (!viewport && (nodeDocument.call(root) !== window.document ||
      root === element || !contains.call(root, element))) return { status: 'unknown', reason: 'root' };
  const client = {};
  const rootRect = viewport ? rectObject(0, 0, width, height) : intersectionRectFor(root, `${api}:root`, client);
  if (!rootRect) return { status: 'unknown', reason: 'root' };
  const layout = typeof margin === 'string' ? imageMargin(margin) : margin;
  const result = layout && measuredIntersection(targetRect, rootRect, layout, element,
    viewport ? null : root, client.box ?? {});
  if (!result) return { status: 'unknown', reason: 'margin' };
  return {
    status: result.isIntersecting ? 'intersecting' : 'not-intersecting',
    targetRect,
    rootRect: rectObject(...result.root),
    intersectionRect: rectObject(...result.intersection),
    intersectionRatio: result.intersectionRatio,
    thresholdIndex: result.thresholdIndex,
    isIntersecting: result.isIntersecting,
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
    unknownByReason[result.reason] = (unknownByReason[result.reason] ?? 0) + 1;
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
  constructor(options, notify) {
    this.options = options;
    this.notify = notify;
    this.observed = new Map();
    // The viewport sweep also drives scroll listeners when there are no
    // active targets. Keep the observer enrolled until explicit disconnect.
    intersectionObservers.add(this);
  }
  observe(element) {
    if (this.observed.has(element)) return;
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
      this.notify(entries);
    } catch (error) {
      recordThrown(error, { type: 'intersection-observer-error' });
    } finally {
      setCheckingSweep(previous);
    }
  }
  #check(element, ticket) {
    if (this.observed.get(element) !== ticket) return;
    const { root, layout, unmeasured } = this.options;
    // The measured-box bridge cannot prove occlusion or delivery timing.
    if (unmeasured) {
      recordMissingBrowserApi(`IntersectionObserver.${unmeasured}`);
      recordIntersectionCheck(element, { status: 'unknown', reason: unmeasured });
      return;
    }
    const result = computeIntersection(element, root, layout, 'IntersectionObserver');
    recordIntersectionCheck(element, result);
    if (result.status === 'unknown') return;
    const { isIntersecting, thresholdIndex } = result;
    if (ticket.thresholdIndex === thresholdIndex && ticket.isIntersecting === isIntersecting) return;
    ticket.thresholdIndex = thresholdIndex;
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
export function installIntersectionObserver(page = window) {
  define('IntersectionObserver', observerInterface(page,
    (options, notify) => new LayoutIntersectionObserver(options, notify)), page);
}
