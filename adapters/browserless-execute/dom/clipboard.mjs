// Editing command probes, the secure context flag and the asynchronous clipboard.
import { baseUrl } from '../host/options.mjs';
import { define, recordMissingBrowserApi, window } from '../host/sandbox.mjs';

export const clipboard = { writes: [], reads: [] };

function isPotentiallyTrustworthyUrl(urlText) {
  let url;
  try {
    url = new URL(urlText);
  } catch {
    return false;
  }
  if (url.protocol === 'https:' || url.protocol === 'wss:' || url.protocol === 'file:') {
    return true;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'ws:') {
    return false;
  }
  const host = url.hostname.toLowerCase();
  const bare = host.endsWith('.') ? host.slice(0, -1) : host;
  if (bare === 'localhost' || bare.endsWith('.localhost')) {
    return true;
  }
  if (host === '[::1]') {
    return true;
  }
  const ipv4 = /^127\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
  if (ipv4) {
    return ipv4.slice(1).every((part) => Number(part) <= 255);
  }
  return false;
}
// Legacy editing commands and the asynchronous Clipboard API are distinct.
// This DOM has no editing backend. A capability check must not advertise a
// command that cannot run, or turn the query into a host clipboard operation.
export function installEditingCommandProbe() {
  const documentPrototype = window.Document.prototype;
  if (!('queryCommandSupported' in documentPrototype) && !('execCommand' in documentPrototype)) {
    const documentElement = Object.getOwnPropertyDescriptor(documentPrototype, 'documentElement').get;
    Object.defineProperty(documentPrototype, 'queryCommandSupported', {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function queryCommandSupported(command) {
        documentElement.call(this); // Use the DOM binding's receiver check.
        if (!arguments.length || typeof command === 'symbol') {
          throw new window.TypeError('queryCommandSupported requires a command string');
        }
        String(command); // DOMString conversion can have observable side effects.
        recordMissingBrowserApi('Document.execCommand');
        return false;
      },
    });
  }
}

export const secureContext = isPotentiallyTrustworthyUrl(window.location?.href ?? baseUrl);
export function installSecureContext() {
  try {
    Object.defineProperty(window, 'isSecureContext', {
      value: secureContext,
      enumerable: true,
      configurable: true,
    });
  } catch {
    define('isSecureContext', secureContext);
  }
}

export function installClipboard() {
  if (secureContext) {
    const clipboardToken = Symbol('dui.clipboard');
    const ClipboardBase = window.EventTarget ?? class {};
    class Clipboard extends ClipboardBase {
      constructor(token) {
        if (token !== clipboardToken) {
          throw new window.TypeError('Illegal constructor');
        }
        super();
      }
      get [Symbol.toStringTag]() {
        return 'Clipboard';
      }
      writeText(data) {
        if (arguments.length < 1) {
          return window.Promise.reject(
            new window.TypeError("Failed to execute 'writeText' on 'Clipboard': 1 argument required, but only 0 present."),
          );
        }
        try {
          const text = String(data);
          clipboard.writes.push({ method: 'writeText', text });
          return window.Promise.resolve(undefined);
        } catch (error) {
          return window.Promise.reject(error);
        }
      }
      write(data) {
        if (arguments.length < 1) {
          return window.Promise.reject(
            new window.TypeError("Failed to execute 'write' on 'Clipboard': 1 argument required, but only 0 present."),
          );
        }
        if (data == null || typeof data[Symbol.iterator] !== 'function') {
          return window.Promise.reject(
            new window.TypeError("Failed to execute 'write' on 'Clipboard': The provided value cannot be converted to a sequence."),
          );
        }
        try {
          const items = [];
          for (const item of data) {
            const types = Array.isArray(item?.types) ? item.types.map(String) : [];
            items.push({ types });
          }
          clipboard.writes.push({ method: 'write', items });
          return window.Promise.resolve(undefined);
        } catch (error) {
          return window.Promise.reject(error);
        }
      }
      readText() {
        clipboard.reads.push({ method: 'readText', status: 'denied', error: 'NotAllowedError' });
        return window.Promise.reject(
          new window.DOMException('Read permission denied.', 'NotAllowedError'),
        );
      }
      read() {
        clipboard.reads.push({ method: 'read', status: 'denied', error: 'NotAllowedError' });
        return window.Promise.reject(
          new window.DOMException('Read permission denied.', 'NotAllowedError'),
        );
      }
    }
    class ClipboardItem {
      constructor(items, options = {}) {
        if (!items || typeof items !== 'object') {
          throw new window.TypeError('ClipboardItem requires an items record');
        }
        const entries = Object.entries(items);
        if (entries.length === 0) {
          throw new window.TypeError('ClipboardItem requires at least one entry');
        }
        this.__duiItems = new Map(entries);
        this.presentationStyle = options?.presentationStyle ?? 'unspecified';
      }
      get [Symbol.toStringTag]() {
        return 'ClipboardItem';
      }
      get types() {
        return Object.freeze([...this.__duiItems.keys()]);
      }
      getType(type) {
        if (!this.__duiItems.has(type)) {
          return window.Promise.reject(
            new window.DOMException(`The type '${type}' was not found`, 'NotFoundError'),
          );
        }
        return window.Promise.resolve(this.__duiItems.get(type));
      }
      static supports(type) {
        return ['text/plain', 'text/html', 'image/png'].includes(String(type));
      }
    }
    define('Clipboard', Clipboard);
    define('ClipboardItem', ClipboardItem);
    const clipboardInstance = new Clipboard(clipboardToken);
    try {
      const navigatorTarget = window.Navigator?.prototype ?? window.navigator;
      Object.defineProperty(navigatorTarget, 'clipboard', {
        configurable: true,
        enumerable: true,
        get() {
          return clipboardInstance;
        },
      });
    } catch { /* navigator remains unknown rather than fabricated */ }
  }
}
