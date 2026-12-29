import { rules, putUnits, popover as p, popoverActions } from "../worker-rules.mts";
import type { Host, Realm } from "./state.mts";
type Button = HTMLButtonElement | HTMLInputElement;
interface Control {
  form?: { _doRequestSubmit(el: Control): void; _doReset(): void };
  type: string;
  _mutable: boolean;
}
// @ts-expect-error jsdom does not publish wrapper utilities.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { buttonKind, isDisabledElement } from "./buttons.mts";
import { hidePopover, showPopover } from "./show-hide.mts";
import { asWrapper, elementState, popoverAttributeState } from "./state.mts";
import {
  firstDescendantElement,
  isShadowIncludingDescendant,
  isShadowIncludingInclusiveDescendant,
  shadowIncludingAncestors,
} from "./tree.mts";
import { checkPopoverValidity } from "./validity.mts";

const explicitPopoverTargets = new WeakMap<Element, Element>();

function getPopovertargetAssociatedElement(element: Element) {
  element = asWrapper(element);
  const explicit = explicitPopoverTargets.get(element) ?? null;
  if (explicit) {
    return shadowIncludingAncestors(element).some((ancestor) =>
      isShadowIncludingDescendant(explicit, ancestor),
    )
      ? explicit
      : null;
  }
  const content = element.getAttribute("popovertarget");
  if (content === null) return null;
  return firstDescendantElement(element.getRootNode(), ({ id }) => id === content);
}
function popoverTargetElement(node: Button) {
  node = asWrapper(node);
  const kind = buttonKind(node);
  const disabled = kind !== p.NONE && isDisabledElement(node);
  const form = kind !== p.NONE && !disabled && !!node.form;
  if (!rules.dui_popover_target(kind, disabled, form)) return null;
  const target = getPopovertargetAssociatedElement(node);
  if (!target || popoverAttributeState(target) === null) return null;
  return target as HTMLElement;
}
function popoverTargetActionState(node: Element) {
  const value = (node.getAttribute("popovertargetaction") ?? "").toLowerCase();
  putUnits(value);
  return rules.dui_popover_action();
}
function runPopoverTargetActivation(host: Host, node: Button, eventTarget: EventTarget | null) {
  node = asWrapper(node);
  eventTarget = asWrapper(eventTarget);
  const popover = popoverTargetElement(node);
  if (!popover) return;
  if (
    isShadowIncludingInclusiveDescendant(eventTarget, popover) &&
    isShadowIncludingDescendant(popover, node)
  )
    return;
  const action = popoverTargetActionState(node);
  const showing = elementState(popover).showing;
  const request = rules.dui_popover_request(showing, action, true);
  if (request === p.CHECK) return;
  if (request === p.HIDE) {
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
export function installTargetProperties(window: Realm, prototype: Button) {
  if (!Object.getOwnPropertyDescriptor(prototype, "popoverTargetElement")) {
    Object.defineProperty(prototype, "popoverTargetElement", {
      configurable: true,
      enumerable: true,
      get() {
        return getPopovertargetAssociatedElement(this);
      },
      set(value: unknown) {
        if (value === null) {
          explicitPopoverTargets.delete(this);
          this.removeAttribute("popovertarget");
          return;
        }
        if (!(value instanceof window.Element)) {
          throw new TypeError("popoverTargetElement can only be set to an Element or null");
        }
        this.setAttribute("popovertarget", "");
        explicitPopoverTargets.set(this, value);
      },
    });
  }
  if (!Object.getOwnPropertyDescriptor(prototype, "popoverTargetAction")) {
    Object.defineProperty(prototype, "popoverTargetAction", {
      configurable: true,
      enumerable: true,
      get() {
        return popoverActions[popoverTargetActionState(this)];
      },
      set(value: unknown) {
        this.setAttribute("popovertargetaction", String(value));
      },
    });
  }
}
export function installActivationBehavior(host: Host) {
  const { document } = host.window;
  const buttonImpl = idlUtils.implForWrapper(document.createElement("button"));
  const inputImpl = idlUtils.implForWrapper(document.createElement("input"));
  const buttonPrototype = Object.getPrototypeOf(buttonImpl);
  const inputPrototype = Object.getPrototypeOf(inputImpl);
  if (!buttonPrototype.__duiPopoverActivationPatched) {
    buttonPrototype._activationBehavior = function activationBehavior(this: Control, event: Event) {
      const node: Button = idlUtils.tryWrapperForImpl(this);
      if (isDisabledElement(node)) return;
      const form = this.form;
      if (form) {
        const kind = rules.dui_popover_activation(false, true, buttonKind(node));
        if (kind === p.SUBMIT) {
          form._doRequestSubmit(this);
          return;
        }
        if (kind === p.RESET) {
          form._doReset();
          return;
        }
        if (kind === p.INERT) return;
      }
      runPopoverTargetActivation(host, node, event?.target ?? null);
    };
    Object.defineProperty(buttonPrototype, "__duiPopoverActivationPatched", { value: true });
  }
  if (!inputPrototype.__duiPopoverActivationPatched) {
    const originalInputActivation = inputPrototype._activationBehavior;
    inputPrototype._activationBehavior = function activationBehavior(this: Control, event: Event) {
      const node: Button = idlUtils.tryWrapperForImpl(this);
      if (!this._mutable) {
        putUnits(this.type);
        if (!rules.dui_popover_input_enabled(false)) return;
      }
      originalInputActivation.call(this, event);
      const form = !!this.form;
      const kind = form && this.type === "button" ? p.BUTTON : p.NONE;
      if (rules.dui_popover_activation(true, form, kind) === p.INERT) return;
      runPopoverTargetActivation(host, node, event?.target ?? null);
    };
    Object.defineProperty(inputPrototype, "__duiPopoverActivationPatched", { value: true });
  }
}
