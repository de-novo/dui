// The popover attribute, its methods and its buttons, which jsdom does not have (HTML §6.12).
import HTMLElementImpl from 'jsdom/lib/jsdom/living/nodes/HTMLElement-impl.js';
import { installPopoverMethods } from './popover/element-methods.mjs';
import { installActivationBehavior, installTargetProperties } from './popover/invokers.mjs';
import { installPopoverSelectors } from './popover/selectors.mjs';
import { hidePopover } from './popover/show-hide.mjs';
import { asWrapper, popoverAttributeState, popoverOpen } from './popover/state.mjs';
import { installToggleEvent } from './popover/toggle-event.mjs';

function installRemovingSteps(host) {
  const { prototype } = HTMLElementImpl.implementation;
  if (prototype.__duiPopoverRemovingPatched) return;
  const originalRemovingSteps = prototype._removingSteps;
  prototype._removingSteps = function removingSteps(isSubtreeRoot, oldAncestor) {
    originalRemovingSteps.call(this, isSubtreeRoot, oldAncestor);
    const element = asWrapper(this);
    if (popoverAttributeState(element) !== null) hidePopover(host, element);
  };
  Object.defineProperty(prototype, '__duiPopoverRemovingPatched', { value: true });
}

/** Gives the elements of one window the popover methods and properties, and returns what they work with. */
export function installPopoverInterfaces(window, { enqueueTask, cancelTask, markVisibilityChanged, defineGlobal }) {
  const host = { window, enqueueTask, cancelTask, markVisibilityChanged };
  installToggleEvent(window, defineGlobal);
  installPopoverMethods(host);
  installTargetProperties(window, window.HTMLButtonElement.prototype);
  installTargetProperties(window, window.HTMLInputElement.prototype);
  return host;
}
export function installPopoverSupport(window, hooks) {
  const host = installPopoverInterfaces(window, hooks);
  installPopoverSelectors();
  installActivationBehavior(host);
  installRemovingSteps(host);
  return {
    serializableState(element) {
      element = asWrapper(element);
      if (!(element instanceof window.HTMLElement) || popoverAttributeState(element) === null) return undefined;
      return { open: popoverOpen(element) };
    },
  };
}
