// When one live layout may answer more than one read.
import { hostObserver } from '../host/observers.mts';
import { isElement, isText } from '../host/node-type.mts';
import { spaceSeparatedTokens } from '../dom/token-lists.mjs';
import { window } from '../host/sandbox.mjs';
import { controlStateRevision, scrollStyleRevision } from '../style/cssom-writes.mjs';
import { finiteMeasurement } from './reads.mjs';
import { layoutMeasurements } from './replay.mjs';
import {
  currentScrollEvidence, hasElementScroll, scrolledElements, viewportScroll,
} from './scroll-state.mjs';

export const movedIntersections = new Set(layoutMeasurements.movedIntersections ?? []);

// A viewport notification checks many targets synchronously. The worker
// can reuse a live document layout only until control returns to the app.
// A nested scroll gets a separate batch and cannot revive the outer one.
export let sweepBatch;
export function clearSweepLayout() {
  sweepBatch?.observer.disconnect();
  sweepBatch = undefined;
}
export const liveIntersections = { snapshots: 0, shared: 0, attemptLimit: 0, layoutLimit: 0 };
export function saveSweepLayout(doc, digest, limited) {
  if (!checkingSweep) return;
  const observer = hostObserver(window, clearSweepLayout);
  observer.observe(doc, { attributes: true, childList: true, subtree: true, characterData: true });
  sweepBatch = { observer, digest, limited, revision: scrollStyleRevision,
    url: window.location.href, x: viewportScroll.x, y: viewportScroll.y };
}
// Reuse a proven live IntersectionObserver layout across later checks when every
// intervening DOM mutation is proven layout-equivalent for unaffected targets:
// - non-empty-to-non-empty text mutations strictly inside a proven fixed
//   `contain: content` subtree (no layout effect outside that subtree);
// - non-presentational attribute or `class` mutations excluded from layout-affecting
//   rules by a complete compiled CSS cascade (subtree-visual transforms/animations
//   invalidate only the mutated element's own subtree).
// Any structural DOM change, CSSOM/control/URL change, unproven scroll, or
// potentially layout-affecting attribute/class invalidates the saved layout.
export let equivalentLayout;
function clearEquivalentLayout() {
  equivalentLayout?.observer.disconnect();
  equivalentLayout = undefined;
}
function isSafeNonPresentationalAttribute(name) {
  if (!name) return false;
  if (name.startsWith('data-') || name.startsWith('aria-')) return true;
  return name === 'no-intersect' || name === 'role' || name === 'title';
}
function indexDocumentElements(root, containedPaths) {
  const elements = new WeakMap();
  const containedRoots = new Set();
  if (!root || !isElement(root)) return { elements, containedRoots };
  const visit = (el, path) => {
    elements.set(el, path);
    if (containedPaths.has(path)) containedRoots.add(el);
    const counts = Object.create(null);
    for (let child = el.firstElementChild; child; child = child.nextElementSibling) {
      const tag = child.localName;
      const index = (counts[tag] ?? 0) + 1;
      counts[tag] = index;
      visit(child, `${path}/${tag}[${index}]`);
    }
  };
  visit(root, `/${root.localName}[1]`);
  return { elements, containedRoots };
}
function containedAncestor(node, containedRoots) {
  if (!containedRoots.size) return null;
  let cur = isElement(node) ? node : node?.parentElement;
  while (cur) {
    if (containedRoots.has(cur)) return cur;
    cur = cur.parentElement;
  }
  return null;
}
function isNonEmptyText(text) {
  return typeof text === 'string' && text.trim().length > 0;
}
function classTokens(value) {
  return new Set(value ? spaceSeparatedTokens(String(value)) : []);
}
function processEquivalentRecords(state, records) {
  if (state.revision !== scrollStyleRevision ||
      state.controlRevision !== controlStateRevision ||
      state.url !== window.location.href) {
    return false;
  }
  if (!records.length) return true;
  const {
    containedRoots, mutatedContainedRoots, invalidatedSubtrees,
    attributesComplete, layoutAttributes, subtreeVisualAttributes,
    layoutClasses, subtreeVisualClasses,
  } = state;
  const addedTimings = new Set();
  for (const record of records) {
    if (record.type === 'characterData') {
      const ownerTag = record.target?.parentElement?.localName;
      if (ownerTag === 'style' || ownerTag === 'script' || ownerTag === 'textarea' || ownerTag === 'title') {
        return false;
      }
      const container = containedAncestor(record.target, containedRoots);
      if (!container) return false;
      if (!isNonEmptyText(record.oldValue) || !isNonEmptyText(record.target?.data)) return false;
      mutatedContainedRoots.add(container);
      continue;
    }
    if (record.type === 'childList') {
      const ownerTag = record.target?.localName;
      if (ownerTag === 'style' || ownerTag === 'script' || ownerTag === 'textarea' || ownerTag === 'title') {
        return false;
      }
      const container = containedAncestor(record.target, containedRoots);
      if (!container || record.target === container) return false;
      const added = [...record.addedNodes];
      const removed = [...record.removedNodes];
      if (!added.length || !removed.length) return false;
      if (!added.every(n => isText(n)) || !removed.every(n => isText(n))) return false;
      const oldText = removed.map(n => n.data ?? '').join('');
      const newText = added.map(n => n.data ?? '').join('');
      if (!isNonEmptyText(oldText) || !isNonEmptyText(newText)) return false;
      mutatedContainedRoots.add(container);
      continue;
    }
    if (record.type === 'attributes') {
      if (!attributesComplete) return false;
      const target = record.target;
      if (!(target instanceof window.HTMLElement)) return false;
      const attr = String(record.attributeName ?? '').toLowerCase();
      if (record.attributeNamespace) return false;
      // Scroll handlers may rewrite the same class on every tick. Check
      // each old value against the exact string, including whitespace and
      // order, before invalidating for selectors such as [class].
      if (attr === 'class' && record.oldValue === target.getAttribute('class')) continue;
      if (layoutAttributes.has(attr)) return false;
      if (subtreeVisualAttributes.has(attr)) invalidatedSubtrees.add(target);
      if (attr === 'class') {
        const oldTokens = classTokens(record.oldValue);
        const newTokens = classTokens(target.getAttribute('class'));
        let subtreeVisual = false;
        for (const token of oldTokens) {
          if (!newTokens.has(token)) {
            if (layoutClasses.has(token)) return false;
            if (subtreeVisualClasses.has(token)) subtreeVisual = true;
          }
        }
        for (const token of newTokens) {
          if (!oldTokens.has(token)) {
            if (layoutClasses.has(token)) return false;
            if (subtreeVisualClasses.has(token)) subtreeVisual = true;
          }
        }
        if (subtreeVisual) invalidatedSubtrees.add(target);
        continue;
      }
      if (attr === 'style' && state.animationPreservesLayout) {
        // A newly added inline declaration list cannot have removed layout
        // properties. Inspect the final CSSOM once for the whole synchronous
        // batch. A delay changes when a transition starts, not its target.
        if (addedTimings.has(target)) continue;
        if (record.oldValue !== null) return false;
        const style = target.style;
        if (!style.length || style.cssText !== target.getAttribute('style')) return false;
        for (let i = 0; i < style.length; i++) {
          const property = style.item(i);
          // CSSOM may expand animation-delay into start and end longhands.
          if (property !== 'animation-delay' && property !== 'animation-delay-start' &&
              property !== 'animation-delay-end' && property !== 'transition-delay') return false;
        }
        addedTimings.add(target);
        invalidatedSubtrees.add(target);
        continue;
      }
      if (!isSafeNonPresentationalAttribute(attr)) return false;
      continue;
    }
    return false;
  }
  return true;
}
export function validateEquivalentLayout() {
  const state = equivalentLayout;
  if (!state) return null;
  if (!processEquivalentRecords(state, state.observer.takeRecords())) {
    clearEquivalentLayout();
    return null;
  }
  return state;
}
export function isElementInvalidated(state, element) {
  for (const bad of state.invalidatedSubtrees) {
    if (bad === element || bad.contains(element)) return true;
  }
  for (const root of state.mutatedContainedRoots) {
    if (element !== root && root.contains(element)) return true;
  }
  return false;
}
export function saveEquivalentLayout(doc, digest, reply) {
  const inv = reply?._invariance;
  clearEquivalentLayout();
  if (!inv || typeof inv !== 'object') return;
  const containedPaths = new Set(Array.isArray(inv.containedSubtrees) ? inv.containedSubtrees : []);
  const { elements, containedRoots } = indexDocumentElements(doc.documentElement, containedPaths);
  const state = {
    digest,
    boxes: reply,
    elements,
    containedRoots,
    mutatedContainedRoots: new Set(),
    invalidatedSubtrees: new Set(),
    attributesComplete: inv.attributesComplete === true,
    animationPreservesLayout: inv.animationPreservesLayout === true,
    layoutAttributes: new Set(Array.isArray(inv.layoutAttributes) ? inv.layoutAttributes : []),
    subtreeVisualAttributes: new Set(Array.isArray(inv.subtreeVisualAttributes) ? inv.subtreeVisualAttributes : []),
    layoutClasses: new Set(Array.isArray(inv.layoutClasses) ? inv.layoutClasses : []),
    subtreeVisualClasses: new Set(Array.isArray(inv.subtreeVisualClasses) ? inv.subtreeVisualClasses : []),
    revision: scrollStyleRevision,
    controlRevision: controlStateRevision,
    url: window.location.href,
    observer: null,
  };
  state.observer = hostObserver(window, (records) => {
    if (equivalentLayout !== state) return;
    if (!processEquivalentRecords(state, records)) clearEquivalentLayout();
  });
  state.observer.observe(doc, {
    attributes: true,
    attributeOldValue: true,
    childList: true,
    subtree: true,
    characterData: true,
    characterDataOldValue: true,
  });
  equivalentLayout = state;
}
export function reuseEquivalentIntersectionBox(element, key) {
  const state = validateEquivalentLayout();
  if (!state) return undefined;
  if (state.elements.get(element) !== key) return undefined;
  if (isElementInvalidated(state, element)) return undefined;
  if (hasElementScroll) {
    for (let p = element.parentElement; p; p = p.parentElement) {
      if (scrolledElements.has(p) && (p.scrollLeft || p.scrollTop) && !currentScrollEvidence(p)) {
        return undefined;
      }
    }
  }
  if (!Object.prototype.hasOwnProperty.call(state.boxes, key)) {
    // Scheduled intersection targets are always retained by rectangle_reply when proven.
    // An absent key in an invariant snapshot means the target is still unproven — return
    // null instead of spending another snapshot on the same unproven target.
    return movedIntersections.has(key) ? null : undefined;
  }
  const box = state.boxes[key];
  return finiteMeasurement(box) && !box.sizeOnly ? box : null;
}
// Synchronous sibling reads can share one live layout until the first
// mutation, stylesheet change, navigation, scroll or microtask boundary.
// A byte-identical replacement is still a different element.
export let siblingBatch;
export function clearSiblingLayout() {
  siblingBatch?.observer.disconnect();
  siblingBatch = undefined;
}
export function saveSiblingLayout(doc, parent, boxes) {
  clearSiblingLayout();
  if (!boxes || parent.children.length > 256) return;
  const clear = () => {
    batch.observer.disconnect();
    if (siblingBatch === batch) siblingBatch = undefined;
  };
  const batch = {
    parent, elements: new WeakSet(parent.children), boxes, revision: scrollStyleRevision,
    url: window.location.href, x: viewportScroll.x, y: viewportScroll.y,
    observer: hostObserver(window, clear),
  };
  batch.observer.observe(doc, { attributes: true, childList: true, subtree: true, characterData: true });
  siblingBatch = batch;
  queueMicrotask(clear);
}
export let checkingSweep = false;
export function setCheckingSweep(checking) {
  checkingSweep = checking;
}
