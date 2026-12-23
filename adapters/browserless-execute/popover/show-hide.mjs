// Showing and hiding a popover (HTML §6.12). `host` is what `installPopoverSupport` received:
// the window, its task queue and the note that a visibility changed.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { focusedDomAnchor, popoverFocusingSteps } from './focus.mjs';
import { asWrapper, documentState, elementState, popoverAttributeState } from './state.mjs';
import { createToggleEvent, queuePopoverToggleEventTask } from './toggle-event.mjs';
import {
  addToTopLayer, processTopLayerRemovals, removeImmediately, requestTopLayerRemoval,
  showingPopoverList, topmostAutoOrHintPopover, topmostPopoverAncestor,
} from './top-layer.mjs';
import { isShadowIncludingInclusiveDescendant } from './tree.mjs';
import { isDomException, validityException, validityResult } from './validity.mjs';

function setVisibility({ markVisibilityChanged }, element, visibility) {
  const state = elementState(element);
  if (state.visibility === visibility) return;
  state.visibility = visibility;
  idlUtils.tryImplForWrapper(element)?._invalidateSelectorState?.();
  markVisibilityChanged();
}
function hidePopoverStackUntil(host, document, endpoint, stackType, { focusPreviousElement, fireEvents }) {
  const list = showingPopoverList(document, stackType);
  const endpointIndex = endpoint ? list.indexOf(endpoint) : -1;
  const lastHideIndex = endpointIndex === -1 ? 0 : endpointIndex + 1;
  const toHide = list.slice(lastHideIndex).reverse();
  const toRemain = list.slice(0, lastHideIndex);
  for (const popover of toHide) {
    hidePopover(host, popover, { focusPreviousElement, fireEvents });
  }
  const remaining = showingPopoverList(document, stackType);
  for (const popover of [...remaining].reverse()) {
    if (toRemain.includes(popover)) continue;
    hidePopover(host, popover, { focusPreviousElement });
  }
}
function destroyCloseWatcher(state) {
  if (!state.closeWatcher) return;
  state.closeWatcher.destroyed = true;
  state.closeWatcher = null;
}
export function hidePopover(host, element, {
  focusPreviousElement = false, fireEvents = false, throwExceptions = false, source = null,
} = {}) {
  const { window } = host;
  element = asWrapper(element);
  let validity = validityResult(window, element, true, null);
  if (validity !== true) {
    if (throwExceptions && isDomException(window, validity)) throw validity;
    return;
  }
  const document = element.ownerDocument;
  const docState = documentState(document);
  const state = elementState(element);
  const nestedHide = state.hiding;
  state.hiding = true;
  if (nestedHide) fireEvents = false;
  docState.hidingPopoverNestingCount += 1;
  const cleanup = () => {
    if (!nestedHide) state.hiding = false;
    docState.hidingPopoverNestingCount -= 1;
  };
  const invalidExit = () => {
    cleanup();
    processTopLayerRemovals(document);
    if (throwExceptions && isDomException(window, validity)) throw validity;
  };
  const autoContains = showingPopoverList(document, 'auto').includes(element);
  const hintContains = showingPopoverList(document, 'hint').includes(element);
  if (state.openedInPopoverMode === 'auto' || state.openedInPopoverMode === 'hint') {
    if (hintContains) {
      hidePopoverStackUntil(host, document, element, 'hint', { focusPreviousElement, fireEvents });
    }
    if (element === docState.hintStackParent) {
      hidePopoverStackUntil(host, document, null, 'hint', { focusPreviousElement, fireEvents });
    }
    if (autoContains) {
      hidePopoverStackUntil(host, document, element, 'auto', { focusPreviousElement, fireEvents });
    }
  }
  validity = validityResult(window, element, true, document);
  if (validity !== true) return invalidExit();
  if (fireEvents) {
    element.dispatchEvent(createToggleEvent(window, 'beforetoggle', {
      oldState: 'open', newState: 'closed', source,
    }));
    validity = validityResult(window, element, true, document);
    if (validity !== true) return invalidExit();
    requestTopLayerRemoval(document, element);
    state.implicitAnchorElement = null;
  } else {
    removeImmediately(document, element);
  }
  state.trigger = null;
  state.openedInPopoverMode = null;
  setVisibility(host, element, 'hidden');
  if (element === docState.hintStackParent || showingPopoverList(document, 'hint').length === 0) {
    docState.hintStackParent = null;
  }
  if (fireEvents) queuePopoverToggleEventTask(host, element, 'open', 'closed', source);
  const previouslyFocused = state.previouslyFocusedElement;
  if (previouslyFocused) {
    state.previouslyFocusedElement = null;
    if (focusPreviousElement && isShadowIncludingInclusiveDescendant(focusedDomAnchor(document), element)) {
      previouslyFocused.focus?.();
    }
  }
  destroyCloseWatcher(state);
  cleanup();
  processTopLayerRemovals(document);
}
export function showPopover(host, element, { throwExceptions = false, source = null } = {}) {
  const { window } = host;
  element = asWrapper(element);
  source = asWrapper(source);
  const document = element.ownerDocument;
  const docState = documentState(document);
  if (docState.showingPopover || docState.hidingPopoverNestingCount !== 0) {
    if (throwExceptions) {
      throw validityException(window, 'InvalidStateError', 'A popover is already being shown or hidden.');
    }
    return;
  }
  let validity = validityResult(window, element, false, null);
  if (validity !== true) {
    if (throwExceptions && isDomException(window, validity)) throw validity;
    return;
  }
  docState.showingPopover = true;
  const cleanupShowing = () => {
    docState.showingPopover = false;
  };
  const invalidExit = () => {
    cleanupShowing();
    if (throwExceptions && isDomException(window, validity)) throw validity;
  };
  const proceed = element.dispatchEvent(createToggleEvent(window, 'beforetoggle', {
    cancelable: true, oldState: 'closed', newState: 'open', source,
  }));
  if (!proceed) {
    cleanupShowing();
    return;
  }
  validity = validityResult(window, element, false, document);
  if (validity !== true) return invalidExit();
  let shouldRestoreFocus = false;
  const originalType = popoverAttributeState(element);
  let effectiveType = originalType;
  let ancestor = null;
  if (originalType === 'auto' || originalType === 'hint') {
    ancestor = topmostPopoverAncestor(element, source);
    if (ancestor && elementState(ancestor).openedInPopoverMode === 'hint' && effectiveType === 'auto') {
      effectiveType = 'hint';
    }
    hidePopoverStackUntil(host, document, ancestor, 'hint', { focusPreviousElement: false, fireEvents: true });
    if (effectiveType === 'auto') {
      hidePopoverStackUntil(host, document, ancestor, 'auto', { focusPreviousElement: false, fireEvents: true });
    }
    if (originalType !== popoverAttributeState(element)) {
      cleanupShowing();
      if (throwExceptions) {
        throw validityException(window, 'InvalidStateError', 'The popover attribute changed while the popover was being shown.');
      }
      return;
    }
    validity = validityResult(window, element, false, document);
    if (validity !== true) return invalidExit();
    if (topmostAutoOrHintPopover(document) === null) shouldRestoreFocus = true;
    const state = elementState(element);
    state.openedInPopoverMode = effectiveType;
    state.closeWatcher = { destroyed: false };
  }
  const state = elementState(element);
  state.previouslyFocusedElement = null;
  const originallyFocused = focusedDomAnchor(document);
  addToTopLayer(document, element);
  if (effectiveType === 'hint' && ancestor && elementState(ancestor).openedInPopoverMode === 'auto') {
    docState.hintStackParent = ancestor;
  }
  setVisibility(host, element, 'showing');
  state.trigger = source;
  state.implicitAnchorElement = source;
  popoverFocusingSteps(element);
  if (shouldRestoreFocus && popoverAttributeState(element) !== null) {
    state.previouslyFocusedElement = originallyFocused;
  }
  cleanupShowing();
  queuePopoverToggleEventTask(host, element, 'closed', 'open', source);
}
