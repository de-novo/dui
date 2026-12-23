// Ephemeral in-memory IndexedDB.
import { define, window } from '../host/sandbox.mjs';

// Standard ephemeral in-memory IndexedDB API (IDBFactory / IDBKeyRange),
// parallel to jsdom's ephemeral localStorage and sessionStorage.
export function installIndexedDb() {
  if (!window.indexedDB) {
    function idbKeyRank(key) {
      if (typeof key === 'number') return 0;
      if (key instanceof Date || key instanceof window.Date) return 1;
      if (typeof key === 'string') return 2;
      if (ArrayBuffer.isView(key) || key instanceof ArrayBuffer) return 3;
      if (Array.isArray(key)) return 4;
      return 5;
    }
    function idbCompareKeys(left, right) {
      const leftRank = idbKeyRank(left);
      const rightRank = idbKeyRank(right);
      if (leftRank !== rightRank) return leftRank < rightRank ? -1 : 1;
      if (leftRank === 0) return left === right ? 0 : (left < right ? -1 : 1);
      if (leftRank === 1) {
        const a = left.getTime();
        const b = right.getTime();
        return a === b ? 0 : (a < b ? -1 : 1);
      }
      if (leftRank === 2) return left === right ? 0 : (left < right ? -1 : 1);
      if (leftRank === 3) {
        const a = left instanceof ArrayBuffer ? new Uint8Array(left) : new Uint8Array(left.buffer, left.byteOffset, left.byteLength);
        const b = right instanceof ArrayBuffer ? new Uint8Array(right) : new Uint8Array(right.buffer, right.byteOffset, right.byteLength);
        const len = Math.min(a.length, b.length);
        for (let i = 0; i < len; i += 1) {
          if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
        }
        return a.length === b.length ? 0 : (a.length < b.length ? -1 : 1);
      }
      if (leftRank === 4) {
        const len = Math.min(left.length, right.length);
        for (let i = 0; i < len; i += 1) {
          const cmp = idbCompareKeys(left[i], right[i]);
          if (cmp !== 0) return cmp;
        }
        return left.length === right.length ? 0 : (left.length < right.length ? -1 : 1);
      }
      const a = String(left);
      const b = String(right);
      return a === b ? 0 : (a < b ? -1 : 1);
    }
    class SandboxIDBKeyRange {
      constructor(lower, upper, lowerOpen, upperOpen) {
        this.lower = lower;
        this.upper = upper;
        this.lowerOpen = Boolean(lowerOpen);
        this.upperOpen = Boolean(upperOpen);
      }
      includes(key) {
        if (this.lower !== undefined) {
          const cmp = idbCompareKeys(key, this.lower);
          if (cmp < 0 || (cmp === 0 && this.lowerOpen)) return false;
        }
        if (this.upper !== undefined) {
          const cmp = idbCompareKeys(key, this.upper);
          if (cmp > 0 || (cmp === 0 && this.upperOpen)) return false;
        }
        return true;
      }
      static only(value) {
        return new SandboxIDBKeyRange(value, value, false, false);
      }
      static lowerBound(lower, open = false) {
        return new SandboxIDBKeyRange(lower, undefined, open, true);
      }
      static upperBound(upper, open = false) {
        return new SandboxIDBKeyRange(undefined, upper, true, open);
      }
      static bound(lower, upper, lowerOpen = false, upperOpen = false) {
        return new SandboxIDBKeyRange(lower, upper, lowerOpen, upperOpen);
      }
    }
    if (!window.IDBKeyRange) define('IDBKeyRange', SandboxIDBKeyRange);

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
      let current = value;
      for (const segment of String(keyPath).split('.')) {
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
        this.transaction._pending += 1;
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
            this.transaction._settleOne();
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
        if (explicitKey !== undefined) return explicitKey;
        if (this.keyPath !== null && this.keyPath !== undefined) {
          const extracted = idbKeyFromPath(value, this.keyPath);
          if (extracted !== undefined) return extracted;
        }
        if (this.autoIncrement) {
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
          const sliced = count !== undefined ? entries.slice(0, count) : entries;
          return sliced.map(([, value]) => idbClone(value));
        });
      }
      getAllKeys(query, count) {
        return this._enqueue(() => {
          const entries = this._sortedEntries(query);
          const sliced = count !== undefined ? entries.slice(0, count) : entries;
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
        this.transaction._pending += 1;
        const entries = this._sortedEntries(query);
        if (direction === 'prev' || direction === 'prevunique') entries.reverse();
        let index = 0;
        const step = () => {
          if (this.transaction._aborted) return;
          if (index < entries.length) {
            const [key, value] = entries[index];
            index += 1;
            request.result = {
              source: this,
              direction,
              key: idbClone(key),
              primaryKey: idbClone(key),
              value: idbClone(value),
              continue() { queueMicrotask(step); },
              advance(count) {
                index += Math.max(0, Number(count) - 1);
                queueMicrotask(step);
              },
            };
            request.readyState = 'done';
            dispatchIdbEvent(request, 'success');
          } else {
            request.result = null;
            request.readyState = 'done';
            dispatchIdbEvent(request, 'success');
            this.transaction._settleOne();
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
        queueMicrotask(() => {
          if (this._pending === 0) this._complete();
        });
      }
      objectStore(name) {
        const storeData = this.db._stores.get(String(name));
        if (!storeData) throw new window.DOMException(`Object store '${name}' not found`, 'NotFoundError');
        return new SandboxIDBObjectStore(storeData, this);
      }
      _settleOne() {
        this._pending -= 1;
        if (this._pending <= 0) {
          queueMicrotask(() => {
            if (this._pending <= 0) this._complete();
          });
        }
      }
      _complete() {
        if (this._completed || this._aborted) return;
        this._completed = true;
        dispatchIdbEvent(this, 'complete');
      }
      commit() {
        this._complete();
      }
      abort() {
        if (this._completed || this._aborted) return;
        this._aborted = true;
        dispatchIdbEvent(this, 'abort');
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
          const targetVersion = version === undefined ? (existing ? existing.version : 1) : Number(version);
          const needsUpgrade = !existing || targetVersion > existing.version;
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
    define('indexedDB', sandboxIndexedDB);
  }
}
