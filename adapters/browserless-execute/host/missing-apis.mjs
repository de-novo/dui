// Evidence for browser APIs and accessors the application asked for and this runtime lacks.
import browserWindowApiCatalog from '../../../rules/browser-window-apis.v1.json' with { type: 'json' };
import webidlAccessorCatalog from '../../../rules/webidl-accessors.v1.json' with { type: 'json' };
import { missingBrowserApis, recordMissingBrowserApi, window } from './sandbox.mjs';

// A getter on an absent global makes `name in window` true before the first
// read. Observe misses below Window.prototype instead. Delegate to jsdom's
// named properties object so element IDs and inherited properties still win.
// The realm's Window, Window.prototype and EventTarget.prototype keep their
// identities, and installing a polyfill needs no special setter.
export function installMissingBrowserApiProbes() {
  const catalog = new Set(browserWindowApiCatalog.globals.filter(name => !(name in window)));
  const prototype = window.Window.prototype;
  const namedProperties = Object.getPrototypeOf(prototype);
  Object.setPrototypeOf(prototype, new Proxy(namedProperties, {
    has(target, name) {
      const present = Reflect.has(target, name);
      if (!present && catalog.has(name)) recordMissingBrowserApi(name);
      return present;
    },
    get(target, name, receiver) {
      const value = Reflect.get(target, name, receiver);
      if (value === undefined && catalog.has(name) && !Reflect.has(target, name)) {
        recordMissingBrowserApi(name);
      }
      return value;
    },
  }));
}

// WebIDL interface attribute facts, resolved from mixins at generation time.
// An assignment to an accessor the standard defines but this runtime lacks
// otherwise becomes a silent expando. Installing a recording setter makes the
// write observable evidence instead. The setter is non-enumerable and adds no
// getter, so reads keep their previous undefined result; it never stores the
// value, because the runtime cannot honor the accessor's behavior. Where the
// runtime has a real implementation anywhere on the prototype chain, the
// closer implementation always wins and no probe is installed.
// The probe is observation-only: the write must behave exactly as it would
// have without the probe, so the value becomes an ordinary own data property
// that shadows the probe accessor on this instance from then on. One recording
// per instance is enough because missingBrowserApis is a name set.
function recordAccessorWrite(receiver, interfaceName, name, value) {
  Object.defineProperty(receiver, name, {
    configurable: true,
    enumerable: true,
    writable: true,
    value,
  });
  recordMissingBrowserApi(`${interfaceName}.${name}`);
}

export function installMissingAccessorProbes() {
  for (const [interfaceName, facts] of Object.entries(webidlAccessorCatalog.interfaces)) {
    const prototype = window[interfaceName]?.prototype;
    if (!prototype || typeof prototype !== 'object') continue;
    // Only readwrite attributes are probed. A write to a readwrite accessor the
    // runtime lacks is how application code depends on the missing feature.
    // Readonly attributes are excluded on purpose: in the reference browser
    // their writes never take effect, and inside this runtime their values are
    // established by the platform implementations themselves — constructor
    // instance state, conditionally installed secure-context members — so
    // intercepting them would both corrupt the implementations and report
    // evidence no application write produced.
    const members = (facts.attributes ?? []).map((name) => [name, false]);
    for (const [name, readonly] of members) {
      try {
        let owner;
        let descriptor;
        for (let cursor = prototype; cursor && !descriptor; cursor = Object.getPrototypeOf(cursor)) {
          const own = Object.getOwnPropertyDescriptor(cursor, name);
          if (own) {
            owner = cursor;
            descriptor = own;
          }
        }
        if (descriptor) {
          if (typeof descriptor.set === 'function' || 'value' in descriptor) continue;
          if (readonly && typeof descriptor.get === 'function') continue;
          // A readwrite accessor the runtime answers only halfway still drops
          // writes silently. Keep the real getter and record the writes.
          if (!descriptor.configurable) {
            recordMissingBrowserApi(`${interfaceName}.${name}`);
            continue;
          }
          Object.defineProperty(owner, name, {
            configurable: true,
            enumerable: descriptor.enumerable ?? false,
            get: descriptor.get,
            set(value) {
              recordAccessorWrite(this, interfaceName, name, value);
            },
          });
          continue;
        }
        Object.defineProperty(prototype, name, {
          configurable: true,
          enumerable: false,
          set(value) {
            recordAccessorWrite(this, interfaceName, name, value);
          },
        });
      } catch (error) {
        missingBrowserApis.push(`accessor probe ${interfaceName}.${name}: ${error instanceof Error ? error.message : String(error)}`);
      }
    }
  }
}
