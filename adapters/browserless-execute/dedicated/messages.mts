// Give the deserialized graph, including cycles and shared backing stores,
// the prototypes captured before the application's scripts run.
import { types } from "node:util";
import {
  MessageChannel,
  moveMessagePortToContext,
  receiveMessageOnPort,
} from "node:worker_threads";
// @ts-expect-error The DOM host ships no declaration for its IDL brand.
import errorEvent from "jsdom/lib/generated/idl/ErrorEvent.js";
import { define } from "../host/sandbox.mjs";
import { bindSerialization, clone, type Packet } from "./serialization.mts";
export { clone, type Packet };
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

// Shared Wasm backing stores can be non-extensible. Use the destination
// context's own native deserializer so its exact intrinsic prototypes are
// installed at allocation. This private, synchronous channel has no listeners
// and carries only the handles validated by the serialization instructions.
function receiveHandles(
  global: Globals,
  native: NonNullable<Packet["native"]>,
  moved: Map<object, object>,
) {
  const { port1, port2 } = new MessageChannel();
  let receiver = port2;
  try {
    receiver = moveMessagePortToContext(port2, global);
    port1.postMessage(native.values);
    const copies = receiveMessageOnPort(receiver)!.message;
    for (let i = 0; i < native.targets.length; i++) moved.set(native.targets[i], copies[i]);
  } finally {
    port1.close();
    receiver.close();
  }
}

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
  const receive = ({ value: data, objects, moved, native }: Packet) => {
    moved = install(objects, moved);
    if (native) receiveHandles(global, native, moved!);
    const seen = new Set<object>();
    const pending: object[] = [];
    // Native transfers already belong to the target. Only traverse data
    // properties of the private, deserialized graph. No page getters run.
    function link(value: unknown): unknown {
      if (value && typeof value === "object") {
        const replacement = moved?.get(value);
        if (replacement) return replacement;
        if (!seen.has(value)) {
          seen.add(value);
          pending.push(value);
        }
      }
      return value;
    }
    const root = link(data);
    while (pending.length) {
      const item = pending.pop()!;
      const proto = pairs.get(Object.getPrototypeOf(item));
      if (ArrayBuffer.isView(item)) link(item.buffer);
      else if (types.isMap(item)) {
        if (moved) {
          const entries = [...item];
          item.clear();
          for (const [key, value] of entries) item.set(link(key), link(value));
        } else {
          for (const [key, value] of item) {
            link(key);
            link(value);
          }
        }
      } else if (types.isSet(item)) {
        if (moved) {
          const values = [...item];
          item.clear();
          for (const value of values) item.add(link(value));
        } else {
          for (const value of item) link(value);
        }
      } else {
        for (const name of Object.getOwnPropertyNames(item)) {
          const slot = Object.getOwnPropertyDescriptor(item, name);
          if (slot && "value" in slot) {
            const value = link(slot.value);
            if (!Object.is(value, slot.value))
              Object.defineProperty(item, name, { ...slot, value });
          }
        }
      }
      if (proto) Object.setPrototypeOf(item, proto);
    }
    return root;
  };
  receivers.set(global, receive);
  return receive;
}

// A borrowed method deserializes in its receiver's realm. Capture the
// intrinsics before application code can replace any of the constructors.
export function installStructuredClone(g: Globals, validation?: number) {
  const Type = g.TypeError;
  receiver(g);
  const { structuredClone } = {
    structuredClone(
      this: Globals | null | undefined,
      value: unknown,
      options: StructuredSerializeOptions | undefined = undefined,
    ) {
      const receive = receivers.get(this ?? g);
      if (!receive) throw new Type("Illegal invocation");
      if (arguments.length === 0) throw new Type("A value is required.");
      return receive(clone(g, value, options, true, validation));
    },
  };
  Object.setPrototypeOf(structuredClone, g.Function.prototype);
  define("structuredClone", structuredClone, g);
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
