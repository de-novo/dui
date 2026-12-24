// `showPopover()`, `hidePopover()`, `togglePopover()` and `popover` of HTML elements.
import { hidePopover, showPopover } from './show-hide.mjs';
import { asWrapper, elementState, popoverAttributeState } from './state.mjs';
import { checkPopoverValidity } from './validity.mjs';

// A call of a method, unlike a click on a button, restores the focus and throws.
const byMethod = { focusPreviousElement: true, fireEvents: true, throwExceptions: true };

function requireHTMLElement(window, receiver, method) {
  const element = asWrapper(receiver);
  if (!(element instanceof window.HTMLElement)) {
    throw new TypeError(`Failed to execute '${method}' on 'HTMLElement': illegal invocation`);
  }
  return element;
}
function dictionaryObject(value, method) {
  if (value === undefined) return {};
  if (value === null || (typeof value !== 'object' && typeof value !== 'function')) {
    throw new TypeError(`Failed to execute '${method}' on 'HTMLElement': the provided value is not an object`);
  }
  return value;
}
function popoverSource(window, options, method) {
  const object = dictionaryObject(options, method);
  if (!('source' in object)) return null;
  const source = object.source;
  if (source === undefined) return null;
  if (!(source instanceof window.HTMLElement)) {
    throw new TypeError(`Failed to execute '${method}' on 'HTMLElement': source is not an HTMLElement`);
  }
  return source;
}
export function installPopoverMethods(host) {
  const { window } = host;
  const prototype = window.HTMLElement.prototype;
  if (typeof prototype.showPopover !== 'function') {
    Object.defineProperty(prototype, 'showPopover', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function showPopoverMethod(options = undefined) {
        const element = requireHTMLElement(window, this, 'showPopover');
        showPopover(host, element, { throwExceptions: true, source: popoverSource(window, options, 'showPopover') });
      },
    });
  }
  if (typeof prototype.hidePopover !== 'function') {
    Object.defineProperty(prototype, 'hidePopover', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function hidePopoverMethod() {
        const element = requireHTMLElement(window, this, 'hidePopover');
        hidePopover(host, element, byMethod);
      },
    });
  }
  if (typeof prototype.togglePopover !== 'function') {
    Object.defineProperty(prototype, 'togglePopover', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function togglePopoverMethod(options = undefined) {
        const element = requireHTMLElement(window, this, 'togglePopover');
        let force = null;
        let source = null;
        if (typeof options === 'boolean') {
          force = options;
        } else {
          const object = dictionaryObject(options, 'togglePopover');
          if ('force' in object && object.force !== undefined) force = Boolean(object.force);
          source = popoverSource(window, object, 'togglePopover');
        }
        const showing = elementState(element).visibility === 'showing';
        if (showing && (force === null || force === false)) {
          hidePopover(host, element, byMethod);
        } else if (force === null || force === true) {
          showPopover(host, element, { throwExceptions: true, source });
        } else {
          checkPopoverValidity(window, element, showing, null);
        }
        return elementState(element).visibility === 'showing';
      },
    });
  }
  if (!Object.getOwnPropertyDescriptor(prototype, 'popover')) {
    Object.defineProperty(prototype, 'popover', {
      configurable: true,
      enumerable: true,
      get() {
        requireHTMLElement(window, this, 'popover');
        return popoverAttributeState(this);
      },
      set(value) {
        requireHTMLElement(window, this, 'popover');
        if (value === null) this.removeAttribute('popover');
        else this.setAttribute('popover', String(value));
      },
    });
  }
}
