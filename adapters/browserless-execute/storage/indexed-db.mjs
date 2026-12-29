// Standard ephemeral in-memory IndexedDB API (IDBFactory / IDBKeyRange),
// parallel to jsdom's ephemeral localStorage and sessionStorage.
import { putUnits, rules } from '../worker-rules.mts';
import { nameInterface } from '../host/platform-names.mjs';
import { define, window } from '../host/sandbox.mjs';
import { SandboxIDBKeyRange, idbCompareKeys } from './indexed-db-keys.mjs';

const idbDatabases = new Map();
const EventTargetBase = window.EventTarget ?? class {};
function idbStringList(names) {
  const list = [...names];
  list.contains = (name) => list.includes(name);
  list.item = (index) => (index >= 0 && index < list.length ? list[index] : null);
  return list;
}
function idbClone(value) {
  try {
    return structuredClone(value);
  } catch {
    return value;
  }
}
function idbKeyFromPath(value, keyPath) {
  if (!keyPath || value === null || typeof value !== 'object') return undefined;
  if (Array.isArray(keyPath)) return keyPath.map((part) => idbKeyFromPath(value, part));
  const path = String(keyPath);
  putUnits(path);
  const address = rules.dui_idb_path();
  const count = new Uint32Array(rules.memory.buffer, address, 1)[0];
  // Getters can reenter the worker and replace its transfer buffers.
  const ends = new Uint32Array(rules.memory.buffer, address + 4, count).slice();
  let current = value;
  let start = 0;
  for (const end of ends) {
    const segment = path.slice(start, end);
    start = end + 1;
    if (current === null || typeof current !== 'object' || !(segment in current)) return undefined;
    current = current[segment];
  }
  return current;
}
function dispatchIdbEvent(target, type, properties = {}) {
  const event = new window.Event(type);
  for (const [prop, val] of Object.entries(properties)) {
    Object.defineProperty(event, prop, { value: val, enumerable: true, configurable: true });
  }
  const handler = target[`on${type}`];
  if (typeof handler === 'function') {
    const wrapper = (ev) => handler.call(target, ev);
    target.addEventListener(type, wrapper, { once: true });
  }
  target.dispatchEvent(event);
}
function makeIdbRequest(source = null, transaction = null) {
  const request = new EventTargetBase();
  request.result = undefined;
  request.error = null;
  request.source = source;
  request.transaction = transaction;
  request.readyState = 'pending';
  request.onsuccess = null;
  request.onerror = null;
  request.onupgradeneeded = null;
  request.onblocked = null;
  return request;
}
function idbMatchQuery(key, query) {
  if (query === undefined || query === null) return true;
  if (typeof query.includes === 'function') return query.includes(key);
  return idbCompareKeys(key, query) === 0;
}
class SandboxIDBObjectStore {
  constructor(storeData, transaction) {
    this._store = storeData;
    this.name = storeData.name;
    this.keyPath = storeData.keyPath;
    this.autoIncrement = storeData.autoIncrement;
    this.transaction = transaction;
  }
  get indexNames() {
    return idbStringList(this._store.indexes.keys());
  }
  _enqueue(fn) {
    const request = makeIdbRequest(this, this.transaction);
    this.transaction._step('request');
    queueMicrotask(() => {
      if (this.transaction._aborted) return;
      try {
        request.result = fn();
        request.readyState = 'done';
        dispatchIdbEvent(request, 'success');
      } catch (error) {
        request.error = error;
        request.readyState = 'done';
        dispatchIdbEvent(request, 'error');
      } finally {
        this.transaction._step('settled');
      }
    });
    return request;
  }
  _sortedEntries(query) {
    const entries = [...this._store.records.entries()]
      .filter(([key]) => idbMatchQuery(key, query))
      .sort(([a], [b]) => idbCompareKeys(a, b));
    return entries;
  }
  _resolveKey(value, explicitKey) {
    // Observe only the properties requested by the rule. Both can run getters.
    let action = rules.dui_idb_key_action(0, explicitKey !== undefined);
    if (action === 1) return explicitKey;
    if (action === 2) {
      const extracted = this.keyPath !== null && this.keyPath !== undefined
        ? idbKeyFromPath(value, this.keyPath) : undefined;
      action = rules.dui_idb_key_action(action, extracted !== undefined);
      if (action === 3) return extracted;
    }
    if (action === 4) action = rules.dui_idb_key_action(action, !!this.autoIncrement);
    if (action === 5) {
      const next = this._store.nextKey;
      this._store.nextKey += 1;
      return next;
    }
    throw new window.DOMException('Key is required for object store without keyPath or autoIncrement', 'DataError');
  }
  get(query) {
    return this._enqueue(() => {
      const found = this._sortedEntries(query)[0];
      return found ? idbClone(found[1]) : undefined;
    });
  }
  getKey(query) {
    return this._enqueue(() => {
      const found = this._sortedEntries(query)[0];
      return found ? idbClone(found[0]) : undefined;
    });
  }
  getAll(query, count) {
    return this._enqueue(() => {
      const entries = this._sortedEntries(query);
      const sliced = count !== undefined ? entries.slice(0, rules.dui_idb_slice(entries.length, +count)) : entries;
      return sliced.map(([, value]) => idbClone(value));
    });
  }
  getAllKeys(query, count) {
    return this._enqueue(() => {
      const entries = this._sortedEntries(query);
      const sliced = count !== undefined ? entries.slice(0, rules.dui_idb_slice(entries.length, +count)) : entries;
      return sliced.map(([key]) => idbClone(key));
    });
  }
  count(query) {
    return this._enqueue(() => this._sortedEntries(query).length);
  }
  put(value, key) {
    return this._enqueue(() => {
      const resolvedKey = this._resolveKey(value, key);
      this._store.records.set(resolvedKey, idbClone(value));
      return resolvedKey;
    });
  }
  add(value, key) {
    return this._enqueue(() => {
      const resolvedKey = this._resolveKey(value, key);
      if (this._store.records.has(resolvedKey)) {
        throw new window.DOMException('Key already exists in the object store', 'ConstraintError');
      }
      this._store.records.set(resolvedKey, idbClone(value));
      return resolvedKey;
    });
  }
  delete(query) {
    return this._enqueue(() => {
      for (const [key] of this._sortedEntries(query)) {
        this._store.records.delete(key);
      }
      return undefined;
    });
  }
  clear() {
    return this._enqueue(() => {
      this._store.records.clear();
      return undefined;
    });
  }
  openCursor(query, direction = 'next') {
    const request = makeIdbRequest(this, this.transaction);
    this.transaction._step('request');
    const entries = this._sortedEntries(query);
    putUnits(typeof direction === 'string' ? direction : '');
    const reverse = Boolean(rules.dui_idb_reverse());
    let index = 0;
    const step = () => {
      const position = rules.dui_idb_position(index, entries.length, reverse, this.transaction._aborted);
      if (position === -2) return;
      if (position !== -1) {
        const [key, value] = entries[position];
        index += 1;
        request.result = {
          source: this,
          direction,
          key: idbClone(key),
          primaryKey: idbClone(key),
          value: idbClone(value),
          continue() { queueMicrotask(step); },
          advance(count) {
            index = rules.dui_idb_advance(index, Number(count));
            queueMicrotask(step);
          },
        };
        request.readyState = 'done';
        dispatchIdbEvent(request, 'success');
      } else {
        request.result = null;
        request.readyState = 'done';
        dispatchIdbEvent(request, 'success');
        this.transaction._step('settled');
      }
    };
    queueMicrotask(step);
    return request;
  }
  openKeyCursor(query, direction = 'next') {
    return this.openCursor(query, direction);
  }
  createIndex(name, keyPath, options = {}) {
    const indexData = { name: String(name), keyPath, unique: Boolean(options?.unique), multiEntry: Boolean(options?.multiEntry) };
    this._store.indexes.set(indexData.name, indexData);
    return indexData;
  }
  deleteIndex(name) {
    this._store.indexes.delete(String(name));
  }
  index(name) {
    const found = this._store.indexes.get(String(name));
    if (!found) throw new window.DOMException(`Index '${name}' not found`, 'NotFoundError');
    return found;
  }
}
class SandboxIDBTransaction extends EventTargetBase {
  constructor(db, storeNames, mode) {
    super();
    this.db = db;
    this.mode = mode;
    this.objectStoreNames = idbStringList(storeNames);
    this.error = null;
    this.oncomplete = null;
    this.onerror = null;
    this.onabort = null;
    this._pending = 0;
    this._completed = false;
    this._aborted = false;
    queueMicrotask(() => this._step('initial'));
  }
  objectStore(name) {
    const storeData = this.db._stores.get(String(name));
    if (!storeData) throw new window.DOMException(`Object store '${name}' not found`, 'NotFoundError');
    return new SandboxIDBObjectStore(storeData, this);
  }
  _step(event) {
    const { _pending, _completed, _aborted } = this;
    putUnits(event);
    const address = rules.dui_idb_transaction(_pending, _completed, _aborted);
    const [pending, completed, aborted, check] = new Float64Array(rules.memory.buffer, address, 4);
    this._pending = pending;
    this._completed = Boolean(completed);
    this._aborted = Boolean(aborted);
    if (check) queueMicrotask(() => this._step('idle'));
    if (completed && !_completed) dispatchIdbEvent(this, 'complete');
    if (aborted && !_aborted) dispatchIdbEvent(this, 'abort');
  }
  commit() {
    this._step('commit');
  }
  abort() {
    this._step('abort');
  }
}
class SandboxIDBDatabase extends EventTargetBase {
  constructor(name, version) {
    super();
    this.name = String(name);
    this.version = version;
    this._stores = new Map();
    this.onabort = null;
    this.onclose = null;
    this.onerror = null;
    this.onversionchange = null;
  }
  get objectStoreNames() {
    return idbStringList(this._stores.keys());
  }
  createObjectStore(name, options = {}) {
    const storeName = String(name);
    if (this._stores.has(storeName)) {
      throw new window.DOMException(`Object store '${storeName}' already exists`, 'ConstraintError');
    }
    const storeData = {
      name: storeName,
      keyPath: options?.keyPath ?? null,
      autoIncrement: Boolean(options?.autoIncrement),
      nextKey: 1,
      records: new Map(),
      indexes: new Map(),
    };
    this._stores.set(storeName, storeData);
    return new SandboxIDBObjectStore(storeData, new SandboxIDBTransaction(this, [storeName], 'versionchange'));
  }
  deleteObjectStore(name) {
    this._stores.delete(String(name));
  }
  transaction(storeNames, mode = 'readonly') {
    const names = Array.isArray(storeNames) ? storeNames.map(String) : [String(storeNames)];
    return new SandboxIDBTransaction(this, names, mode);
  }
  close() {}
}
const sandboxIndexedDB = {
  open(name, version) {
    const dbName = String(name);
    const request = makeIdbRequest();
    queueMicrotask(() => {
      const existing = idbDatabases.get(dbName);
      const oldVersion = existing ? existing.version : 0;
      const targetVersion = rules.dui_idb_version(!!existing, oldVersion, version !== undefined, version === undefined ? 0 : Number(version));
      const needsUpgrade = rules.dui_idb_upgrade(!!existing, existing?.version ?? 0, targetVersion);
      let db = existing;
      if (!db) {
        db = new SandboxIDBDatabase(dbName, targetVersion);
        idbDatabases.set(dbName, db);
      } else if (needsUpgrade) {
        db.version = targetVersion;
      }
      request.result = db;
      if (needsUpgrade) {
        request.transaction = new SandboxIDBTransaction(db, db.objectStoreNames, 'versionchange');
        dispatchIdbEvent(request, 'upgradeneeded', { oldVersion, newVersion: targetVersion });
        request.transaction = null;
      }
      request.readyState = 'done';
      dispatchIdbEvent(request, 'success');
    });
    return request;
  },
  deleteDatabase(name) {
    const dbName = String(name);
    const request = makeIdbRequest();
    queueMicrotask(() => {
      const existing = idbDatabases.get(dbName);
      const oldVersion = existing ? existing.version : 0;
      idbDatabases.delete(dbName);
      request.result = undefined;
      request.readyState = 'done';
      dispatchIdbEvent(request, 'success', { oldVersion, newVersion: null });
    });
    return request;
  },
  databases() {
    return window.Promise.resolve(
      [...idbDatabases.values()].map((db) => ({ name: db.name, version: db.version })),
    );
  },
  cmp(first, second) {
    return idbCompareKeys(first, second);
  },
};

export function installIndexedDb() {
  nameInterface(SandboxIDBObjectStore, 'IDBObjectStore');
  nameInterface(SandboxIDBTransaction, 'IDBTransaction');
  nameInterface(SandboxIDBDatabase, 'IDBDatabase');
  if (window.indexedDB) return;
  if (!window.IDBKeyRange) define('IDBKeyRange', SandboxIDBKeyRange);
  define('indexedDB', sandboxIndexedDB);
}
