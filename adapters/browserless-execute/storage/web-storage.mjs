// Declared storage and cookies, and what the application read from them.
import { state } from '../host/artifacts.mjs';
import { window } from '../host/sandbox.mjs';

export const runtimeStorageReads = [];
const runtimeStorageReadIndexes = new Map();
function recordRuntimeStorageRead(area, key, value) {
  const valueType = value === null ? 'null' : typeof value;
  const recordKey = `${area}\u0000${key ?? ''}\u0000${valueType}\u0000${value != null}`;
  const existing = runtimeStorageReadIndexes.get(recordKey);
  if (existing !== undefined) {
    runtimeStorageReads[existing].count += 1;
    return;
  }
  if (runtimeStorageReads.length >= 512) return;
  runtimeStorageReadIndexes.set(recordKey, runtimeStorageReads.length);
  runtimeStorageReads.push({
    area,
    key: key == null ? null : String(key),
    valueType,
    present: value != null,
    count: 1,
    keyUnproven: key == null ? 'the runtime API exposes the whole cookie jar, so the consumed key is not observable' : undefined,
  });
}

function storageValues(area) {
  return state.environment?.[area] ?? state[area] ?? (area === 'storage' ? state.environment?.storage ?? {} : {});
}
export function seedStorage() {
  for (const [key, value] of Object.entries(storageValues('storage'))) {
    window.localStorage.setItem(key, String(value));
  }
  for (const [key, value] of Object.entries(storageValues('sessionStorage'))) {
    window.sessionStorage.setItem(key, String(value));
  }
  for (const [name, value] of Object.entries(state.environment?.cookies ?? state.cookies ?? {})) {
    window.document.cookie = `${name}=${String(value)}; path=/`;
  }
}

/** What the page has stored so far, by the names that a state uses. Looking is no read of the page. */
export function storedEntries() {
  const cookie = readCookies ? readCookies.call(window.document) : window.document.cookie;
  const cookies = cookie.split('; ').filter(Boolean).map((pair) => {
    const at = pair.indexOf('=');
    return at < 0 ? ['', pair] : [pair.slice(0, at), pair.slice(at + 1)];
  });
  const entries = (property) => {
    const area = backings[property] ?? window[property];
    return Object.fromEntries(Array.from({ length: area.length }, (_, index) => {
      const key = area.key(index);
      return [key, area.getItem(key)];
    }));
  };
  return {
    storage: entries('localStorage'),
    sessionStorage: entries('sessionStorage'),
    cookies: Object.fromEntries(cookies),
  };
}

const backings = {};
let readCookies = null;
function instrumentedStorageArea(area, backing) {
  const standardProperties = new Set(['constructor', 'key', 'getItem', 'setItem', 'removeItem', 'clear', 'length']);
  return new Proxy(backing, {
    get(target, property) {
      if (property === 'getItem') {
        return function getItem(key) {
          const value = target.getItem(key);
          recordRuntimeStorageRead(area, String(key), value);
          return value;
        };
      }
      const value = Reflect.get(target, property, target);
      if (typeof value === 'function' && property !== 'constructor') return value.bind(target);
      if (typeof property === 'string' && !standardProperties.has(property)) {
        recordRuntimeStorageRead(area, property, value);
      }
      return value;
    },
    set(target, property, value) {
      if (typeof property === 'string' && !standardProperties.has(property)) {
        target.setItem(property, String(value));
        return true;
      }
      return Reflect.set(target, property, value);
    },
    deleteProperty(target, property) {
      if (typeof property === 'string' && !standardProperties.has(property)) {
        target.removeItem(property);
        return true;
      }
      return Reflect.deleteProperty(target, property);
    },
  });
}
export function installStorageReads() {
  for (const [property, area] of [['localStorage', 'localStorage'], ['sessionStorage', 'sessionStorage']]) {
    const descriptor = Object.getOwnPropertyDescriptor(window, property);
    if (!descriptor?.configurable || typeof descriptor.get !== 'function') continue;
    const backing = descriptor.get.call(window);
    backings[property] = backing;
    const instrumented = instrumentedStorageArea(area, backing);
    Object.defineProperty(window, property, {
      configurable: true,
      enumerable: descriptor.enumerable,
      get() {
        return instrumented;
      },
    });
  }
  const cookieDescriptor = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(window.document), 'cookie');
  if (cookieDescriptor?.configurable && typeof cookieDescriptor.get === 'function') {
    readCookies = cookieDescriptor.get;
    Object.defineProperty(Object.getPrototypeOf(window.document), 'cookie', {
      ...cookieDescriptor,
      get() {
        const value = cookieDescriptor.get.call(this);
        recordRuntimeStorageRead('cookie', null, value);
        return value;
      },
    });
  }
}
