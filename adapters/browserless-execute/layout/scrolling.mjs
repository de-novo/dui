// Viewport and element scrolling (CSSOM View).
import { height, width } from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';
import {
  dispatchingViewportScroll, scheduleVirtual, setDispatchingViewportScroll, setSweepScrollDispatch,
} from '../time/virtual-tasks.mjs';
import { measurementBoxFor, recordMeasurementRead } from './box-lookups.mjs';
import { deliverIntersections, intersectionObservers } from './intersection-observer.mjs';
import { layoutMeasurements } from './replay.mjs';
import {
  currentScrollEvidence, localScrollBounds, noteElementScroll, queuedElementScrolls, rememberScroll,
  scrollEvidence, unsupportedScrollContext, viewportScroll,
} from './scroll-state.mjs';

export function pageScrollExtent(axis, size) {
  let extent = 0;
  for (const box of Object.values(layoutMeasurements.boxes)) {
    if (!box?.hidden && !box?.insideScrollport && Number.isFinite(box?.[axis]) && Number.isFinite(box?.[size])) {
      extent = Math.max(extent, box[axis] + box[size]);
    }
  }
  return extent;
}
function notifyViewportScroll() {
  // Callbacks can disconnect or resubscribe while this notification runs.
  // Newly registered targets have their own queued initial delivery.
  const pending = Array.from(intersectionObservers, observer => [observer, [...observer.observed]]);
  deliverIntersections(pending);
}
function setViewportScroll(x, y, mode = 'instant') {
  // A non-finite argument can itself be an unanswered geometry read.
  if (!Number.isFinite(x) || !Number.isFinite(y)) {
    unresolvedScrolls++;
    return;
  }
  const left = Math.max(0, x);
  const top = Math.max(0, y);
  // The sweep visits the initial position too. Visiting a checkpoint
  // alone must not start a listener, delayed task or new screen state.
  if (left === viewportScroll.x && top === viewportScroll.y) return;
  if (mode === 'smooth') {
    unresolvedScrolls++;
    return;
  }
  viewportScroll.x = left;
  viewportScroll.y = top;
  // CSSOM View: a viewport scroll fires `scroll` at the Document, bubbling to the Window,
  // so listeners on either observe the document as the event target.
  const outer = dispatchingViewportScroll;
  setDispatchingViewportScroll(true);
  try {
    window.document.dispatchEvent(new window.Event('scroll', { bubbles: true }));
  } finally {
    setDispatchingViewportScroll(outer);
  }
  notifyViewportScroll();
}
// Only move the viewport when the layout bridge can locate the target. A
// skipped scroll can affect later reads and event handlers, so retain it as
// separate uncertainty, not as a non-finite value returned to the client.
export let unresolvedScrolls = 0;
function scrollDestination(start, size, current, extent, alignment) {
  const end = start + size;
  if (alignment === 'start') return start;
  if (alignment === 'end') return end - extent;
  if (alignment === 'center') return start + (size - extent) / 2;
  const before = start < current;
  const after = end > current + extent;
  if (before === after) return current;
  const alignStart = before ? size <= extent : size > extent;
  return alignStart ? start : end - extent;
}

function queueElementScroll(element) {
  if (queuedElementScrolls.has(element)) return;
  queuedElementScrolls.add(element);
  scheduleVirtual(() => {
    queuedElementScrolls.delete(element);
    element.dispatchEvent(new window.Event('scroll'));
  }, 0, [], false);
}

export function installElementScrolling() {
  for (const api of ['scroll', 'scrollTo', 'scrollBy']) {
    if (api in window.Element.prototype) continue;
    Object.defineProperty(window.Element.prototype, api, {
      configurable: true, enumerable: true, writable: true,
      value: function (...args) {
        return new window.Promise(resolve => {
          if (!(this instanceof window.Element)) throw new window.TypeError('Illegal invocation');
          const options = args.length >= 2 ? { left: args[0], top: args[1] } : args[0] ?? {};
          if (typeof options !== 'object' && typeof options !== 'function') {
            throw new window.TypeError('Invalid scroll options');
          }
          const rawBehavior = options.behavior;
          const behavior = rawBehavior === undefined ? 'auto' : String(rawBehavior);
          if (!['auto', 'instant', 'smooth'].includes(behavior)) {
            throw new window.TypeError('Invalid scroll behavior');
          }
          let needsOffset = api === 'scrollBy';
          const coordinate = (value, current) => {
            if (value === undefined && args.length < 2) {
              needsOffset = true;
              return current;
            }
            return (api === 'scrollBy' ? current : 0) + (+value);
          };
          const left = coordinate(options.left, this.scrollLeft);
          const top = coordinate(options.top, this.scrollTop);
          const found = measurementBoxFor(this);
          // Current bounds cannot reconstruct a prior offset after a resize.
          const staleOffset = found.flowRead && needsOffset && (this.scrollLeft || this.scrollTop) &&
            !currentScrollEvidence(this);
          const bounds = staleOffset ? null : localScrollBounds(this, found.box);
          // A non-finite input can itself be an unproven metric from the bridge.
          if (!bounds || behavior === 'smooth' || !Number.isFinite(left) || !Number.isFinite(top)) {
            scrollEvidence.delete(this);
            unresolvedScrolls++;
            recordMeasurementRead(this, api, { ...found, box: null });
            return;
          }
          const x = Math.max(0, Math.min(left, bounds.left));
          const y = Math.max(0, Math.min(top, bounds.top));
          recordMeasurementRead(this, api, found, { left: x, top: y });
          if (x !== this.scrollLeft || y !== this.scrollTop) {
            this.scrollLeft = x;
            this.scrollTop = y;
            noteElementScroll(this);
            rememberScroll(this, found, x, y, bounds);
            queueElementScroll(this);
            notifyViewportScroll();
          }
          resolve(Object.assign(new window.Object(), { interrupted: false }));
        });
      },
    });
  }
  if (!('scrollIntoView' in window.Element.prototype)) {
    Object.defineProperty(window.Element.prototype, 'scrollIntoView', {
      configurable: true, enumerable: true, writable: true,
      value: function scrollIntoView(options = true) {
        return new window.Promise((resolve, reject) => {
          if (!(this instanceof window.Element)) {
            reject(new window.TypeError('Illegal invocation'));
            return;
          }
          const dict = options !== null && (typeof options === 'object' || typeof options === 'function');
          const values = dict ? options : { block: options || options === null ? 'start' : 'end' };
          const option = (key, fallback) => {
            const value = values[key];
            if (value === undefined) return fallback;
            if (typeof value === 'symbol') throw new window.TypeError('Invalid scrollIntoView option');
            return String(value);
          };
          const behavior = option('behavior', 'auto');
          const block = option('block', 'start');
          const container = option('container', 'all');
          const inline = option('inline', 'nearest');
          const alignments = ['start', 'center', 'end', 'nearest'];
          if (!alignments.includes(block) || !alignments.includes(inline) ||
              !['all', 'nearest'].includes(container) || !['instant', 'auto', 'smooth'].includes(behavior)) {
            reject(new window.TypeError('Invalid scrollIntoView option'));
            return;
          }
          const done = () => resolve(Object.assign(new window.Object(), { interrupted: false }));
          if (!this.isConnected || this.ownerDocument !== window.document) return done();
          const found = measurementBoxFor(this);
          const box = found.box;
          if (box?.hidden) return done();
          if (!box || behavior === 'smooth' || unsupportedScrollContext(this)) {
            for (let parent = this.parentElement; parent; parent = parent.parentElement) {
              scrollEvidence.delete(parent);
            }
            unresolvedScrolls++;
            recordMeasurementRead(this, 'scrollIntoView', { ...found, box: null });
            // Like an unanswered request, do not signal completion of an unproven operation.
            return;
          }
          const x = scrollDestination(box.x, box.width, viewportScroll.x, width, inline);
          const y = scrollDestination(box.y, box.height, viewportScroll.y, height, block);
          const left = Math.max(0, Math.min(x, pageScrollExtent('x', 'width') - width));
          const top = Math.max(0, Math.min(y, pageScrollExtent('y', 'height') - height));
          recordMeasurementRead(this, 'scrollIntoView', found, { left, top });
          if (left !== viewportScroll.x || top !== viewportScroll.y) setViewportScroll(left, top);
          done();
        });
      },
    });
  }
}

export function installViewportScrolling() {
  define('scrollTo', (...args) => {
    const pair = args.length >= 2;
    const options = pair ? { left: args[0], top: args[1] } : args[0] ?? {};
    if (typeof options !== 'object' && typeof options !== 'function') {
      throw new window.TypeError('Invalid scroll options');
    }
    const behavior = options.behavior;
    const mode = behavior === undefined ? 'auto' : String(behavior);
    if (!['auto', 'instant', 'smooth'].includes(mode)) throw new window.TypeError('Invalid scroll behavior');
    const coordinate = value => !pair && value === undefined ? undefined : +value;
    const left = coordinate(options.left) ?? viewportScroll.x;
    const top = coordinate(options.top) ?? viewportScroll.y;
    setViewportScroll(left, top, mode);
  });
  Object.defineProperty(window, 'scrollX', { configurable: true, get: () => viewportScroll.x });
  Object.defineProperty(window, 'scrollY', { configurable: true, get: () => viewportScroll.y });
  Object.defineProperty(window, 'pageXOffset', { configurable: true, get: () => viewportScroll.x });
  Object.defineProperty(window, 'pageYOffset', { configurable: true, get: () => viewportScroll.y });
}

export function sweepViewportTo(y) {
  setSweepScrollDispatch(true);
  try {
    setViewportScroll(0, y);
  } finally {
    setSweepScrollDispatch(false);
  }
}
