// JS owns live handles, IDL wrappers, real callback realms and microtasks.
// The private Wasm agent sees only ids, flags and exact DOMString names.
import { types } from "node:util";
// @ts-expect-error jsdom has no declarations for its generated interfaces.
import observerIDL from "jsdom/lib/generated/idl/MutationObserver.js";
// @ts-expect-error As above.
import recordIDL from "jsdom/lib/generated/idl/MutationRecord.js";
// @ts-expect-error As above.
import observerImpl from "jsdom/lib/jsdom/living/mutation-observer/MutationObserver-impl.js";
// @ts-expect-error As above.
import events from "jsdom/lib/jsdom/living/helpers/events.js";
// @ts-expect-error As above.
import reportException from "jsdom/lib/jsdom/living/helpers/runtime-script-errors.js";
import { observers as code, putUnits, rules } from "../worker-rules.mts";
import { bindObserverEvents, type NodeHandle } from "./observer-events.mts";

type Page = Window & typeof globalThis;
type Realm = {
  page: Page;
  Type: TypeErrorConstructor;
  copy: (items: MutationRecord[]) => MutationRecord[];
  monitorMethods: PropertyDescriptorMap;
};
type Callback = MutationCallback & { objectReference: MutationCallback };
const realms = new WeakMap<object, Realm>();
const objectRealms = new WeakMap<object, Realm>();
const monitor = Symbol();
const Native = observerImpl.implementation;
function step(operation: number, a = 0, b = 0, present = 0, flags = 0) {
  return rules.dui_observer(operation, a, b, present, flags);
}
const enqueue = queueMicrotask;

// Register every Window before the first script can replace its intrinsics.
export function bindObserverRealm(page: Page) {
  const { Array: List, TypeError: Type } = page;
  const { observe, disconnect, takeRecords } = page.MutationObserver.prototype;
  const realm = {
    page,
    Type,
    copy: List.from.bind(List) as Realm["copy"],
    monitorMethods: Object.getOwnPropertyDescriptors({ observe, disconnect, takeRecords }),
  };
  realms.set(page, realm);
  realms.set(page.Function.prototype, realm);
  objectRealms.set(page.Object.prototype, realm);
}

function realmFor(callback: MutationCallback, fallback: Realm) {
  // A proxy may run a descriptor trap even when hidden behind another
  // proxy. Neither inspect it nor assume its target created the callback.
  if (types.isProxy(callback)) return fallback;

  // GetPrototypeFromConstructor falls back to the constructor's intrinsic
  // Object.prototype when the new target supplies a non-object prototype.
  // Only Object runs. The callback (including a bound constructor) is
  // never called, and its mutable prototype chain need not be consulted.
  // https://tc39.es/ecma262/#sec-getprototypefromconstructor
  try {
    const slot = Object.getOwnPropertyDescriptor(callback, "prototype");
    let source = callback;
    if (slot && !slot.configurable && !slot.writable) {
      // A proxy cannot hide a frozen data property. Binding gives us a
      // constructor without its own prototype. Bind reads name and length,
      // so supply only data values, never a getter or inherited property.
      const guarded = new Proxy(callback, {
        get: (fn, key) => Object.getOwnPropertyDescriptor(fn, key)?.value,
      });
      source = Reflect.apply(Function.prototype.bind, guarded, [null]);
    }
    const target = new Proxy(source, { get: () => null });
    const object = Reflect.construct(Object, [], target);
    const realm = objectRealms.get(Object.getPrototypeOf(object));
    if (realm) return realm;
  } catch {
    // Arrows and methods cannot be used as new targets.
  }

  let proto: object | null = callback;
  while (proto && !types.isProxy(proto)) {
    const realm = realms.get(proto);
    if (realm) return realm;
    proto = Object.getPrototypeOf(proto);
  }
  return fallback;
}

let nextId = 0;
function issueId() {
  if (nextId === 0x7fffffff) throw new Error("Mutation observer handle space exhausted.");
  return ++nextId;
}

const nodeIds = new WeakMap<NodeHandle, number>();
const owners = new WeakMap<NodeHandle, Set<PageObserver>>();
const roots = new Map<number, WeakRef<NodeHandle>>();
const droppedRoot = new FinalizationRegistry<number>((id) => {
  roots.delete(id);
  step(code.FORGET, id);
});
const observers = new Map<number, WeakRef<PageObserver>>();
const droppedObserver = new FinalizationRegistry<number>((id) => observers.delete(id));

function identify(node: NodeHandle) {
  let id = nodeIds.get(node);
  if (id === undefined) {
    id = issueId();
    nodeIds.set(node, id);
  }
  return id;
}

const members = {
  attributes: code.ATTRIBUTES,
  characterData: code.CHARACTER_DATA,
  childList: code.CHILD_LIST,
  subtree: code.SUBTREE,
  attributeOldValue: code.ATTRIBUTE_OLD,
  characterDataOldValue: code.CHARACTER_OLD,
  attributeFilter: code.ATTRIBUTE_FILTER,
};

class PageObserver {
  readonly id = issueId();
  readonly realm: Realm;
  readonly callbackRealm: Realm;
  readonly callback: MutationCallback;
  readonly wrapper: MutationObserver;
  records: MutationRecord[] = [];

  constructor(page: Page, callback: Callback, wrapper: MutationObserver) {
    const realm = realms.get(page);
    if (!realm) throw new Error("Mutation observer created before its Window was bound.");
    this.realm = realm;
    this.callback = callback.objectReference;
    this.callbackRealm = realmFor(this.callback, this.realm);
    this.wrapper = wrapper;
    droppedObserver.register(this, this.id);
  }

  observe(target: NodeHandle, options: MutationObserverInit) {
    // jsdom's IDL has already evaluated the dictionary and the sequence.
    let present = 0;
    let flags = 0;
    for (const key of Object.keys(members) as (keyof typeof members)[]) {
      if (options[key] !== undefined) present |= members[key];
      if (options[key]) flags |= members[key];
    }
    for (const entry of options.attributeFilter ?? []) {
      putUnits(entry);
      step(code.FILTER_NAME);
    }
    const id = identify(target);
    if (!step(code.OBSERVE, this.id, id, present, flags)) {
      throw new this.realm.Type("Invalid MutationObserver options.");
    }
    let listeners = owners.get(target);
    if (!listeners) {
      listeners = new Set();
      owners.set(target, listeners);
      roots.set(id, new WeakRef(target));
      droppedRoot.register(target, id);
    }
    listeners.add(this);
    if (!observers.has(this.id)) observers.set(this.id, new WeakRef(this));
  }

  disconnect() {
    step(code.DISCONNECT, this.id);
    observers.delete(this.id);
    for (let id = step(code.UNLINK); id; id = step(code.UNLINK)) {
      const node = roots.get(id)?.deref();
      if (node) owners.get(node)?.delete(this);
    }
    this.records = [];
  }

  takeRecords() {
    const batch = this.records;
    this.records = [];
    return this.realm.copy(batch);
  }

  notify() {
    const batch = this.records;
    this.records = [];
    if (!batch.length) return;
    try {
      Reflect.apply(this.callback, this.wrapper, [this.callbackRealm.copy(batch), this.wrapper]);
    } catch (error) {
      reportException(this.callbackRealm.page, error);
    }
  }
}

let pending = new Map<number, PageObserver>();
let slots = new Map<number, NodeHandle>();

function notify() {
  const current = pending;
  const signals = slots;
  pending = new Map();
  slots = new Map();
  step(code.BEGIN);
  for (let id = step(code.NOTIFY); id; id = step(code.NOTIFY)) {
    current.get(id)!.notify();
  }
  for (let id = step(code.SLOT); id; id = step(code.SLOT)) {
    events.fireAnEvent("slotchange", signals.get(id), undefined, { bubbles: true });
  }
}

export function installObservers(page: Page) {
  bindObserverRealm(page);
  // The Web IDL binding keeps constructor, receiver and dictionary
  // conversion. Only the worker can supply the private monitor token.
  observerImpl.implementation = class extends Native {
    readonly #client?: PageObserver;

    constructor(
      global: Page,
      args: [Callback],
      data: { wrapper: MutationObserver; [monitor]?: boolean },
    ) {
      super(global, args);
      if (!data[monitor]) this.#client = new PageObserver(global, args[0], data.wrapper);
    }

    observe(node: NodeHandle, options: MutationObserverInit) {
      return this.#client ? this.#client.observe(node, options) : super.observe(node, options);
    }

    disconnect() {
      return this.#client ? this.#client.disconnect() : super.disconnect();
    }

    takeRecords() {
      return this.#client ? this.#client.takeRecords() : super.takeRecords();
    }
  };
  bindObserverEvents({
    observing: () => observers.size !== 0,
    record(input) {
      for (let node: NodeHandle | null = input.target; node; node = node.parentNode) {
        const id = nodeIds.get(node);
        if (id) step(code.ANCESTOR, id);
      }
      for (const node of input.removedNodes) step(code.REMOVED, identify(node));
      if (input.attributeName !== null) putUnits(input.attributeName);
      const type = input.attributeNamespace !== null ? code.NAMESPACED : members[input.type];
      const schedule = step(code.MUTATE, type, nodeIds.get(input.target));
      for (let id = step(code.RECIPIENT); id; id = step(code.RECIPIENT)) {
        const observer = observers.get(id)!.deref()!;
        pending.set(id, observer);
        const action = step(code.RECORD);
        if (action !== code.CLEANUP) {
          observer.records.push(
            recordIDL.create(input.target._globalObject, [], {
              ...input,
              oldValue: action === code.WITH_OLD ? input.oldValue : null,
            }),
          );
        }
      }
      if (schedule) enqueue(notify);
    },
    signal(slot) {
      const id = identify(slot);
      slots.set(id, slot);
      if (step(code.SIGNAL, id)) enqueue(notify);
    },
  });
}

type Unparsed = { handle: MutationObserver; callback: MutationCallback };
const unparsed: Unparsed[] = [];

/** Runs `change`, a step of the parser. No observer of `scriptObserver` hears of it. */
export function withoutParserRecords(change: () => void) {
  for (const { handle, callback } of unparsed) {
    const records = handle.takeRecords();
    if (records.length) callback(records, handle);
  }
  change();
  for (const { handle } of unparsed) handle.takeRecords();
}

/** Observes what scripts do with the document. The nodes that the parser inserts are no news. */
export function scriptObserver(page: Page, callback: MutationCallback): MutationObserver {
  const handle = hostObserver(page, callback);
  unparsed.push({ handle, callback });
  return handle;
}

export function hostObserver(page: Page, callback: MutationCallback): MutationObserver {
  // A monitor may start after an application has replaced the public
  // prototype, e.g. when a shadow root is attached. Keep the IDL methods
  // private to this handle so that observing it cannot run page code.
  const handle = observerIDL.create(page, [callback], { [monitor]: true });
  return Object.defineProperties(handle, realms.get(page)!.monitorMethods);
}
