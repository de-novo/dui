// Give the deserialized graph, including cycles and shared backing stores,
// the prototypes captured before the application's scripts run.
import { types } from "node:util";
// @ts-expect-error The DOM host ships no declaration for its IDL brand.
import errorEvent from "jsdom/lib/generated/idl/ErrorEvent.js";
import { bindSerialization, type Packet } from "./serialization.mts";
export { clone, type Packet } from "./serialization.mts";
export type Globals = typeof globalThis & EventTarget;
export type Transfer = Transferable[] | StructuredSerializeOptions;

const prototypes = [
  Object,
  Array,
  Map,
  Set,
  Date,
  RegExp,
  Boolean,
  String,
  Number,
  BigInt,
  Error,
  EvalError,
  RangeError,
  ReferenceError,
  SyntaxError,
  TypeError,
  URIError,
  ArrayBuffer,
  DataView,
  Int8Array,
  Uint8Array,
  Uint8ClampedArray,
  Int16Array,
  Uint16Array,
  Int32Array,
  Uint32Array,
  Reflect.get(globalThis, "Float16Array"),
  Float32Array,
  Float64Array,
  BigInt64Array,
  BigUint64Array,
];

const receivers = new WeakMap<Globals, (packet: Packet) => unknown>();

export function receiver(global: Globals) {
  const existing = receivers.get(global);
  if (existing) return existing;
  const pairs = new Map<object, object>();
  for (const type of prototypes) {
    if (!type) continue;
    const mirror = Reflect.get(global, type.name);
    if (mirror) pairs.set(type.prototype, mirror.prototype);
  }
  const install = bindSerialization(global);
  const receive = ({ value: data, objects }: Packet) => {
    install(objects);
    const seen = new Set<object>();
    const pending: unknown[] = [data];
    while (pending.length) {
      const item = pending.pop();
      if (!item || typeof item !== "object" || seen.has(item)) continue;
      seen.add(item);
      const proto = pairs.get(Object.getPrototypeOf(item));
      if (ArrayBuffer.isView(item)) pending.push(item.buffer);
      else if (types.isMap(item)) {
        for (const [key, value] of item) pending.push(key, value);
      } else if (types.isSet(item)) {
        for (const value of item) pending.push(value);
      } else {
        for (const name of Object.getOwnPropertyNames(item)) {
          const slot = Object.getOwnPropertyDescriptor(item, name);
          if (slot && "value" in slot) pending.push(slot.value);
        }
      }
      if (proto) Object.setPrototypeOf(item, proto);
    }
    return data;
  };
  receivers.set(global, receive);
  return receive;
}

export function attribute(
  target: EventTarget,
  event: string,
  globalError = false,
  validate?: (value: object) => unknown,
) {
  const handlers = new WeakMap<EventTarget, EventListener>();
  const { addEventListener, removeEventListener } = target;
  function dispatch(this: EventTarget, value: Event) {
    const handler = handlers.get(this);
    if (!handler) return;
    if (globalError && errorEvent.is(value)) {
      const error = value as ErrorEvent;
      if (
        Reflect.apply(handler, this, [
          error.message,
          error.filename,
          error.lineno,
          error.colno,
          error.error,
        ]) === true
      )
        value.preventDefault();
    } else if ((Reflect.apply(handler, this, [value]) as unknown) === false) value.preventDefault();
  }
  Object.defineProperty(target, "on" + event, {
    enumerable: true,
    configurable: true,
    get(this: EventTarget) {
      validate?.(this);
      return handlers.get(this) ?? null;
    },
    set(this: EventTarget, value) {
      validate?.(this);
      const next = typeof value === "function" ? value : null;
      if (next) {
        if (!handlers.has(this)) Reflect.apply(addEventListener, this, [event, dispatch]);
        handlers.set(this, next);
      } else if (handlers.delete(this)) {
        Reflect.apply(removeEventListener, this, [event, dispatch]);
      }
    },
  });
}
