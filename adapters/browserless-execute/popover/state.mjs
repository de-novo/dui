// What the runtime keeps about popovers and their documents (HTML §6.12).
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { nodeTypeOf } from '../host/node-type.mts';

const HTML_NS = 'http://www.w3.org/1999/xhtml';
const elementStates = new WeakMap();
const documentStates = new WeakMap();

export function asWrapper(node) {
  return node ? (idlUtils.tryWrapperForImpl(node) ?? node) : null;
}
export function isHtmlElement(node) {
  return nodeTypeOf(node) === 1 && node.namespaceURI === HTML_NS;
}
export function elementState(element) {
  element = asWrapper(element);
  let state = elementStates.get(element);
  if (!state) {
    state = {
      visibility: 'hidden',
      trigger: null,
      hiding: false,
      toggleTaskTracker: null,
      closeWatcher: null,
      openedInPopoverMode: null,
      previouslyFocusedElement: null,
      implicitAnchorElement: null,
    };
    elementStates.set(element, state);
  }
  return state;
}
export function documentState(document) {
  document = asWrapper(document);
  let state = documentStates.get(document);
  if (!state) {
    state = {
      topLayer: [],
      pendingTopLayerRemoval: [],
      showingPopover: false,
      hidingPopoverNestingCount: 0,
      hintStackParent: null,
    };
    documentStates.set(document, state);
  }
  return state;
}
export function popoverAttributeState(element) {
  element = asWrapper(element);
  if (!isHtmlElement(element) || !element.hasAttribute('popover')) return null;
  const value = element.getAttribute('popover').toLowerCase();
  if (value === '' || value === 'auto') return 'auto';
  if (value === 'hint') return 'hint';
  return 'manual';
}
export function popoverOpen(element) {
  element = asWrapper(element);
  return popoverAttributeState(element) !== null && elementState(element).visibility === 'showing';
}
