import type { Host, Define, Realm } from "./popover/state.mts";
type Hooks = Omit<Host, "window"> & { defineGlobal: Define };
interface Removing {
  __duiPopoverRemovingPatched?: boolean;
  _removingSteps(root: boolean, ancestor: Node): void;
}
// The popover attribute, its methods and its buttons, which jsdom does not have (HTML §6.12).
import HTMLElementImpl from "jsdom/lib/jsdom/living/nodes/HTMLElement-impl.js";
import { installPopoverMethods } from "./popover/element-methods.mts";
import { installActivationBehavior, installTargetProperties } from "./popover/invokers.mts";
import { installPopoverSelectors } from "./popover/selectors.mts";
import { hidePopover } from "./popover/show-hide.mts";
import { asWrapper, popoverAttributeState, popoverOpen } from "./popover/state.mts";
import { installToggleEvent } from "./popover/toggle-event.mts";

function installRemovingSteps(host: Host) {
  const prototype = HTMLElementImpl.implementation.prototype as Removing;
  if (prototype.__duiPopoverRemovingPatched) return;
  const originalRemovingSteps = prototype._removingSteps;
  prototype._removingSteps = function removingSteps(isSubtreeRoot, oldAncestor) {
    originalRemovingSteps.call(this, isSubtreeRoot, oldAncestor);
    const element = asWrapper(this as unknown as HTMLElement);
    if (popoverAttributeState(element) !== null) hidePopover(host, element);
  };
  Object.defineProperty(prototype, "__duiPopoverRemovingPatched", { value: true });
}

/** Gives the elements of one window the popover methods and properties, and returns what they work with. */
export function installPopoverInterfaces(
  window: Realm,
  { enqueueTask, cancelTask, markVisibilityChanged, defineGlobal }: Hooks,
) {
  const host = { window, enqueueTask, cancelTask, markVisibilityChanged };
  installToggleEvent(window, defineGlobal);
  installPopoverMethods(host);
  installTargetProperties(window, window.HTMLButtonElement.prototype);
  installTargetProperties(window, window.HTMLInputElement.prototype);
  return host;
}
export function installPopoverSupport(window: Realm, hooks: Hooks) {
  const host = installPopoverInterfaces(window, hooks);
  installPopoverSelectors();
  installActivationBehavior(host);
  installRemovingSteps(host);
  return {
    serializableState(element: unknown) {
      element = asWrapper(element);
      if (!(element instanceof window.HTMLElement) || popoverAttributeState(element) === null)
        return undefined;
      return { open: popoverOpen(element) };
    },
  };
}
