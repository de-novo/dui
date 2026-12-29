import { rules, popover as p } from "../worker-rules.mts";
import type { Realm, Host } from "./state.mts";
// `showPopover()`, `hidePopover()`, `togglePopover()` and `popover` of HTML elements.
import { hidePopover, showPopover } from "./show-hide.mts";
import { asWrapper, elementState, popoverAttributeState } from "./state.mts";
import { checkPopoverValidity } from "./validity.mts";

// A call of a method, unlike a click on a button, restores the focus and throws.
const byMethod = { focusPreviousElement: true, fireEvents: true, throwExceptions: true };

function requireHTMLElement(window: Realm, receiver: unknown, method: string) {
  const element = asWrapper(receiver);
  if (!(element instanceof window.HTMLElement)) {
    throw new TypeError(`Failed to execute '${method}' on 'HTMLElement': illegal invocation`);
  }
  return element;
}
function dictionaryObject(value: unknown, method: string): object {
  if (value === undefined) return {};
  if (value === null || (typeof value !== "object" && typeof value !== "function")) {
    throw new TypeError(
      `Failed to execute '${method}' on 'HTMLElement': the provided value is not an object`,
    );
  }
  return value;
}
function popoverSource(window: Realm, options: unknown, method: string) {
  const object = dictionaryObject(options, method);
  if (!("source" in object)) return null;
  const source = object.source;
  if (source === undefined) return null;
  if (!(source instanceof window.HTMLElement)) {
    throw new TypeError(
      `Failed to execute '${method}' on 'HTMLElement': source is not an HTMLElement`,
    );
  }
  return source;
}
export function installPopoverMethods(host: Host) {
  const { window } = host;
  const prototype = window.HTMLElement.prototype;
  if (typeof prototype.showPopover !== "function") {
    Object.defineProperty(prototype, "showPopover", {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function showPopoverMethod(this: unknown, options: unknown = undefined) {
        const element = requireHTMLElement(window, this, "showPopover");
        showPopover(host, element, {
          throwExceptions: true,
          source: popoverSource(window, options, "showPopover"),
        });
      },
    });
  }
  if (typeof prototype.hidePopover !== "function") {
    Object.defineProperty(prototype, "hidePopover", {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function hidePopoverMethod() {
        const element = requireHTMLElement(window, this, "hidePopover");
        hidePopover(host, element, byMethod);
      },
    });
  }
  if (typeof prototype.togglePopover !== "function") {
    Object.defineProperty(prototype, "togglePopover", {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function togglePopoverMethod(this: unknown, options: unknown = undefined) {
        const element = requireHTMLElement(window, this, "togglePopover");
        let force = null;
        let source = null;
        if (typeof options === "boolean") {
          force = options;
        } else {
          const object = dictionaryObject(options, "togglePopover");
          if ("force" in object && object.force !== undefined) force = Boolean(object.force);
          source = popoverSource(window, object, "togglePopover");
        }
        const showing = elementState(element).showing;
        const request = rules.dui_popover_request(
          showing,
          force === null ? p.TOGGLE : force ? p.SHOW : p.HIDE,
          false,
        );
        if (request === p.HIDE) {
          hidePopover(host, element, byMethod);
        } else if (request === p.SHOW) {
          showPopover(host, element, { throwExceptions: true, source });
        } else {
          checkPopoverValidity(window, element, showing, null);
        }
        return elementState(element).showing;
      },
    });
  }
  if (!Object.getOwnPropertyDescriptor(prototype, "popover")) {
    Object.defineProperty(prototype, "popover", {
      configurable: true,
      enumerable: true,
      get() {
        requireHTMLElement(window, this, "popover");
        return popoverAttributeState(this);
      },
      set(value: unknown) {
        requireHTMLElement(window, this, "popover");
        if (value === null) this.removeAttribute("popover");
        else this.setAttribute("popover", String(value));
      },
    });
  }
}
