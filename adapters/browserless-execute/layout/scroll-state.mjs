// Where the viewport and the scrolled elements are, with the evidence for each offset.
import { hostObserver } from '../host/observers.mts';
import { xpath } from '../host/paths.mts';
import { window } from '../host/sandbox.mjs';
import { scrollStyleRevision } from '../style/cssom-writes.mjs';
import { boxLookupsAligned, layoutMeasurements } from './replay.mjs';

export const viewportScroll = { x: 0, y: 0 };

export function unsupportedScrollContext(target) {
  for (let el = target; el; el = el.parentElement) {
    const css = window.getComputedStyle(el);
    if (css.position === 'fixed' || css.position === 'sticky' ||
        (css.writingMode && css.writingMode !== 'horizontal-tb') || css.direction === 'rtl' || el.dir === 'rtl' ||
        css.scrollBehavior === 'smooth' || (css.scrollSnapType && css.scrollSnapType !== 'none') ||
        (css.transform && css.transform !== 'none')) return true;
    if (el !== target && [css.overflow, css.overflowX, css.overflowY]
      .some(value => value && value !== 'visible')) return true;
    for (const side of ['Top', 'Left', 'Bottom', 'Right']) {
      const inset = el === target ? css['scrollMargin' + side] : css['scrollPadding' + side];
      if (inset && inset !== 'auto' && inset !== '0px') return true;
    }
  }
  return false;
}
// CSSOM View §6. Element movement is local to the measured scroll container.
// Its descendants' layout boxes are still in unscrolled document coordinates.
export const scrolledElements = new WeakSet();
export const queuedElementScrolls = new WeakSet();
export let hasElementScroll = false;
export function noteElementScroll(element) {
  hasElementScroll = true;
  scrolledElements.add(element);
}
// A rectangle from the previous round is not a live measurement. Once a
// scroll succeeds, conservatively discard its evidence on any DOM or rule
// change. Even a sibling can affect layout through selectors or grid tracks.
export let scrollEvidence = new WeakMap();
let scrollObserver;
function invalidateScrollEvidence() {
  scrollEvidence = new WeakMap();
}
export function rememberScroll(element, found, left, top, bounds) {
  if (left === 0 && top === 0) {
    scrollEvidence.delete(element);
    return;
  }
  if (!scrollObserver) {
    scrollObserver = hostObserver(window, invalidateScrollEvidence);
    scrollObserver.observe(window.document, {
      subtree: true, attributes: true, childList: true, characterData: true,
    });
  } else if (scrollObserver.takeRecords().length) {
    invalidateScrollEvidence();
  }
  // A live check proves movement at this instant. Only the snapshot
  // writer also requires the final bounds to match those at the call.
  // A live flow reply measures this element in the current document. A
  // settled reply additionally needs an aligned replay occurrence.
  if (!found.flowRead && (layoutMeasurements.boxes[found.key] !== found.box ||
      (layoutMeasurements.lookups.length && !boxLookupsAligned))) {
    scrollEvidence.delete(element);
    return;
  }
  scrollEvidence.set(element, {
    path: found.key, styleRevision: scrollStyleRevision,
    offset: { left, top, maxLeft: bounds.left, maxTop: bounds.top },
  });
}
export function currentScrollEvidence(element) {
  const evidence = scrollEvidence.get(element);
  if (!evidence) return undefined;
  if (scrollObserver.takeRecords().length) {
    invalidateScrollEvidence();
    return undefined;
  }
  const { path, styleRevision, offset } = evidence;
  if (styleRevision !== scrollStyleRevision || xpath(element) !== path ||
      element.scrollLeft !== offset.left || element.scrollTop !== offset.top) return undefined;
  return evidence;
}
export function snapshotScroll(element) {
  const evidence = currentScrollEvidence(element);
  if (!evidence) return undefined;
  const { path, offset } = evidence;
  const bounds = localScrollBounds(element, layoutMeasurements.boxes[path]);
  if (bounds?.left !== offset.maxLeft || bounds?.top !== offset.maxTop) return undefined;
  return offset;
}
export function elementScrollOffset(element) {
  let x = 0, y = 0;
  if (hasElementScroll) {
    for (let node = element.parentElement; node; node = node.parentElement) {
      if (!scrolledElements.has(node)) continue;
      // Out-of-flow and sticky descendants need containing-block or inset evidence.
      for (let child = element; child && child !== node; child = child.parentElement) {
        const position = window.getComputedStyle(child).position;
        if (position && position !== 'static' && position !== 'relative') return null;
      }
      x += node.scrollLeft;
      y += node.scrollTop;
    }
  }
  return { x, y };
}

export function localScrollBounds(element, box) {
  if (!box || element === window.document.documentElement || element === window.document.body ||
      !element.isConnected || element.ownerDocument !== window.document ||
      unsupportedScrollContext(element)) return null;
  const css = window.getComputedStyle(element);
  const [x, y = x] = css.overflow.split(/\s+/);
  const scrollable = value => ['hidden', 'auto', 'scroll'].includes(value);
  const ox = css.overflowX || x;
  const oy = css.overflowY || y;
  // A visible axis computes to auto when the other axis scrolls.
  const available = value => !value || value === 'visible' || scrollable(value);
  if ((!scrollable(ox) && !scrollable(oy)) || !available(ox) || !available(oy) ||
      css.flexDirection?.endsWith('reverse')) return null;
  const { scrollWidth, scrollHeight, clientWidth, clientHeight } = box;
  if (![scrollWidth, scrollHeight, clientWidth, clientHeight].every(n => Number.isFinite(n) && n >= 0) ||
      scrollWidth < clientWidth || scrollHeight < clientHeight) return null;
  return { left: scrollWidth - clientWidth, top: scrollHeight - clientHeight };
}
