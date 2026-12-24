// Buttons that show and hide a popover: `popovertarget` and `popovertargetaction`.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { buttonTypeState, isButtonElement, isDisabledElement, isSubmitButtonElement } from './buttons.mjs';
import { hidePopover, showPopover } from './show-hide.mjs';
import { asWrapper, elementState, popoverAttributeState } from './state.mjs';
import {
  firstDescendantElement, isShadowIncludingDescendant, isShadowIncludingInclusiveDescendant, shadowIncludingAncestors,
} from './tree.mjs';
import { checkPopoverValidity } from './validity.mjs';

const explicitPopoverTargets = new WeakMap();

function getPopovertargetAssociatedElement(element) {
  element = asWrapper(element);
  const explicit = explicitPopoverTargets.get(element) ?? null;
  if (explicit) {
    return shadowIncludingAncestors(element).some((ancestor) => isShadowIncludingDescendant(explicit, ancestor))
      ? explicit
      : null;
  }
  const content = element.getAttribute('popovertarget');
  if (content === null) return null;
  return firstDescendantElement(element.getRootNode(), ({ id }) => id === content);
}
function popoverTargetElement(node) {
  node = asWrapper(node);
  if (!isButtonElement(node) || isDisabledElement(node)) return null;
  if (node.form && isSubmitButtonElement(node)) return null;
  const target = getPopovertargetAssociatedElement(node);
  if (!target || popoverAttributeState(target) === null) return null;
  return target;
}
function popoverTargetActionState(node) {
  const value = (node.getAttribute('popovertargetaction') ?? '').toLowerCase();
  return value === 'show' || value === 'hide' ? value : 'toggle';
}
function runPopoverTargetActivation(host, node, eventTarget) {
  node = asWrapper(node);
  eventTarget = asWrapper(eventTarget);
  const popover = popoverTargetElement(node);
  if (!popover) return;
  if (isShadowIncludingInclusiveDescendant(eventTarget, popover) && isShadowIncludingDescendant(popover, node)) return;
  const action = popoverTargetActionState(node);
  const showing = elementState(popover).visibility === 'showing';
  if ((action === 'show' && showing) || (action === 'hide' && !showing)) return;
  if (showing) {
    hidePopover(host, popover, { focusPreviousElement: true, fireEvents: true, source: node });
    return;
  }
  let validity = false;
  try {
    validity = checkPopoverValidity(host.window, popover, false, null);
  } catch {
    validity = false;
  }
  if (validity === true) showPopover(host, popover, { source: node });
}
export function installTargetProperties(window, prototype) {
  if (!Object.getOwnPropertyDescriptor(prototype, 'popoverTargetElement')) {
    Object.defineProperty(prototype, 'popoverTargetElement', {
      configurable: true,
      enumerable: true,
      get() {
        return getPopovertargetAssociatedElement(this);
      },
      set(value) {
        if (value === null) {
          explicitPopoverTargets.delete(this);
          this.removeAttribute('popovertarget');
          return;
        }
        if (!(value instanceof window.Element)) {
          throw new TypeError('popoverTargetElement can only be set to an Element or null');
        }
        this.setAttribute('popovertarget', '');
        explicitPopoverTargets.set(this, value);
      },
    });
  }
  if (!Object.getOwnPropertyDescriptor(prototype, 'popoverTargetAction')) {
    Object.defineProperty(prototype, 'popoverTargetAction', {
      configurable: true,
      enumerable: true,
      get() {
        return popoverTargetActionState(this);
      },
      set(value) {
        this.setAttribute('popovertargetaction', String(value));
      },
    });
  }
}
export function installActivationBehavior(host) {
  const { document } = host.window;
  const buttonImpl = idlUtils.implForWrapper(document.createElement('button'));
  const inputImpl = idlUtils.implForWrapper(document.createElement('input'));
  const buttonPrototype = Object.getPrototypeOf(buttonImpl);
  const inputPrototype = Object.getPrototypeOf(inputImpl);
  if (!buttonPrototype.__duiPopoverActivationPatched) {
    buttonPrototype._activationBehavior = function activationBehavior(event) {
      const node = asWrapper(this);
      if (isDisabledElement(node)) return;
      const form = this.form;
      if (form) {
        if (isSubmitButtonElement(node)) {
          form._doRequestSubmit(this);
          return;
        }
        if (buttonTypeState(node) === 'reset') {
          form._doReset();
          return;
        }
        if (buttonTypeState(node) === 'auto') return;
      }
      runPopoverTargetActivation(host, node, event?.target ?? null);
    };
    Object.defineProperty(buttonPrototype, '__duiPopoverActivationPatched', { value: true });
  }
  if (!inputPrototype.__duiPopoverActivationPatched) {
    const originalInputActivation = inputPrototype._activationBehavior;
    inputPrototype._activationBehavior = function activationBehavior(event) {
      const node = asWrapper(this);
      if (!this._mutable && this.type !== 'checkbox' && this.type !== 'radio') return;
      originalInputActivation.call(this, event);
      if (this.form && this.type !== 'button') return;
      runPopoverTargetActivation(host, node, event?.target ?? null);
    };
    Object.defineProperty(inputPrototype, '__duiPopoverActivationPatched', { value: true });
  }
}
