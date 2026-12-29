// Declared storage and cookies, and what the application read from them.
import { rules, putUnits } from '../worker-rules.mts';
import { state } from '../host/artifacts.mjs';
import { window } from '../host/sandbox.mjs';

export const runtimeStorageReads = [];
function recordRuntimeStorageRead(area, key, value) {
  const valueType = value === null ? 'null' : typeof value;
  const recordKey = `${area}\u0000${key ?? ''}\u0000${valueType}\u0000${value != null}`;
  putUnits(recordKey);
  const existing = rules.dui_storage_read();
  if (existing >= 0) {
    runtimeStorageReads[existing].count += 1;
    return;
  }
  if (existing === -2) return;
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
  putUnits(cookie);
  const cookies = [];
  for (let start = 0; start < cookie.length;) {
    const end = rules.dui_storage_cookie(start);
    if (end > start) {
      const at = rules.dui_storage_equals(start, end);
      cookies.push(at < 0 ? ['', cookie.slice(start, end)] : [cookie.slice(start, at), cookie.slice(at + 1, end)]);
    }
    start = end + 2;
  }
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
  function named(property) {
    if (typeof property !== 'string') return false;
    putUnits(property);
    return rules.dui_storage_named();
  }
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
      if (named(property)) {
        recordRuntimeStorageRead(area, property, value);
      }
      return value;
    },
    set(target, property, value) {
      if (named(property)) {
        target.setItem(property, String(value));
        return true;
      }
      return Reflect.set(target, property, value);
    },
    deleteProperty(target, property) {
      if (named(property)) {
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
