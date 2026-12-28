// Keep the engine's identity table across writes. A native value is copied
// when reached, and the staged graph refers back to that same snapshot.
import { types } from "node:util";
import { Deserializer, Serializer } from "node:v8";
import urls from "whatwg-url/webidl2js-wrapper.js";
// @ts-expect-error jsdom does not publish declarations for its registry.
import idl from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error jsdom does not publish declarations for Blob handles.
import blob from "jsdom/lib/generated/idl/Blob.js";
// @ts-expect-error jsdom does not publish declarations for File handles.
import file from "jsdom/lib/generated/idl/File.js";
// @ts-expect-error jsdom has no declarations for the FileList factory.
import fileList from "jsdom/lib/generated/idl/FileList.js";
import exception from "jsdom/lib/generated/idl/DOMException.js";
import { messages as op, rules } from "../worker-rules.mts";
import {
  registerHostChecks,
  registerWasmChecks,
  registerRecordChecks,
  needsNativeRecordCheck,
} from "./host-slots.mts";
import { checkStreams, moveHandles, streamBrand } from "./streams.mts";
import { transfers, type Intrinsics } from "./transfers.mts";
import type { Globals, Transfer } from "./messages.mts";

type Holder = { target: object; kind: number; args: unknown[] };
export type Packet = {
  value: unknown;
  objects: Holder[];
  moved?: Map<object, object>;
  native?: { targets: object[]; values: object[] };
};
type Realm = Intrinsics & { concat: typeof String.prototype.concat };
const realms = new WeakMap<Globals, Realm>();
const platform = new WeakSet<object>();
const checks = new WeakMap<object, Function>();
registerHostChecks(checks);
const codecs = [TextEncoder, TextDecoder].map((type) => ({
  name: type.name,
  encoding: Object.getOwnPropertyDescriptor(type.prototype, "encoding")!.get!,
}));
const stackGetters = new WeakMap<Function, { global: Globals; Error: ErrorConstructor }>();
const token = {};

// These weak collections have internal slots even after changing their
// prototype. The fresh, private token can never match a registration.
function hasWeakSlots(value: object) {
  try {
    Reflect.apply(WeakRef.prototype.deref, value, []);
    return true;
  } catch {
    try {
      Reflect.apply(FinalizationRegistry.prototype.unregister, value, [token]);
      return true;
    } catch {
      return false;
    }
  }
}

// Use the prototype to select a brand check. A subclass can own enumerable
// properties and an ordinary object can inherit the same prototype.
// Never invoke a proxy's getPrototypeOf trap.
function hasPrivateSlots(value: object) {
  let proto = Object.getPrototypeOf(value);
  while (proto && !types.isProxy(proto)) {
    const check = checks.get(proto);
    if (check) {
      try {
        Reflect.apply(check, value, []);
        return true;
      } catch {
        return false;
      }
    }
    proto = Object.getPrototypeOf(proto);
  }
  return false;
}

// Test internal slots even after a prototype change. Reading an expando or
// trusting a toStringTag would misclassify ordinary records and subclasses.
const wasmExports = WebAssembly.Module.exports;
const memoryBuffer = Object.getOwnPropertyDescriptor(WebAssembly.Memory.prototype, "buffer")!.get!;
function wasmBrand(value: object) {
  try {
    const buffer = Reflect.apply(memoryBuffer, value, []);
    return types.isSharedArrayBuffer(buffer) ? op.SHARED_STORE : op.UNCLONEABLE;
  } catch {
    try {
      Reflect.apply(wasmExports, WebAssembly.Module, [value]);
      return op.MODULE;
    } catch {
      return op.RECORD;
    }
  }
}

const typed = Object.getPrototypeOf(Uint8Array.prototype);
const typedValues = Uint8Array.prototype.values;
const typedBuffer = Object.getOwnPropertyDescriptor(typed, "buffer")!.get!;
const dataBuffer = Object.getOwnPropertyDescriptor(DataView.prototype, "buffer")!.get!;
const dataLength = Object.getOwnPropertyDescriptor(DataView.prototype, "byteLength")!.get!;

// These intrinsic operations validate the view and read its backing store
// without consulting shadowing properties or a mutable constructor.
function viewBrand(value: object, listed: Set<object>) {
  const data = types.isDataView(value);
  try {
    Reflect.apply(data ? dataLength : typedValues, value, []);
    const buffer = Reflect.apply(data ? dataBuffer : typedBuffer, value, []);
    if (types.isSharedArrayBuffer(buffer)) return op.SHARED_STORE;
    return listed.has(buffer) ? op.TRANSFERRED : op.NATIVE;
  } catch {
    return op.UNCLONEABLE;
  }
}

function brand(value: object, listed: Set<object>): number {
  if (listed.has(value)) return op.TRANSFERRED;
  // A genuine FileList is itself a host proxy. The private brand check
  // distinguishes it from an application proxy without running any traps.
  if (fileList.is(value)) return op.FILE_LIST;
  if (
    types.isProxy(value) ||
    types.isPromise(value) ||
    types.isWeakMap(value) ||
    types.isWeakSet(value) ||
    types.isSymbolObject(value) ||
    types.isMapIterator(value) ||
    types.isSetIterator(value) ||
    types.isModuleNamespaceObject(value) ||
    types.isGeneratorObject(value) ||
    types.isArgumentsObject(value)
  )
    return op.UNCLONEABLE;
  if (types.isSharedArrayBuffer(value)) return op.SHARED_STORE;
  if (types.isCryptoKey(value)) return op.KEY;
  if (Array.isArray(value)) return op.ARRAY;
  if (types.isMap(value)) return op.MAP;
  if (types.isSet(value)) return op.SET;
  if (file.is(value)) return op.FILE;
  if (blob.is(value)) return op.BLOB;
  if (exception.is(value)) return op.EXCEPTION;
  if (
    platform.has(value) ||
    idl.implForWrapper(value) ||
    urls.URL.is(value) ||
    urls.URLSearchParams.is(value)
  )
    return op.PLATFORM;
  if (types.isNativeError(value)) return op.ERROR;
  if (types.isArrayBufferView(value)) return viewBrand(value, listed);
  if (
    types.isAnyArrayBuffer(value) ||
    types.isDate(value) ||
    types.isRegExp(value) ||
    types.isBoxedPrimitive(value)
  )
    return op.NATIVE;
  const stream = streamBrand(value);
  if (stream !== op.PLATFORM) return stream;
  return hasPrivateSlots(value) || hasWeakSlots(value) ? op.UNCLONEABLE : wasmBrand(value);
}

// Only inspect potential host records whose brand cannot be proven by a
// non-consuming accessor. A native rejection must precede every property
// read. Never test an iterator by advancing it, even for a frozen receiver.
const nativeClone = globalThis.structuredClone;
const cloneErrorName = Object.getOwnPropertyDescriptor(DOMException.prototype, "name")!.get!;
function recordSource(value: object, fail: () => DOMException) {
  if (!needsNativeRecordCheck(value)) return value;
  // Existing graph edges must stay in the original memory map. A separate
  // native traversal of a nested value could invoke its getters twice or
  // duplicate a File, a transferred handle or a self-reference.
  for (const key of Object.keys(value)) {
    const field = Object.getOwnPropertyDescriptor(value, key)?.value;
    if (field !== null && typeof field === "object") return value;
  }
  try {
    return nativeClone(value) as object;
  } catch (error) {
    // A getter on a genuine record may throw any application value.
    let rejected = false;
    try {
      rejected = Reflect.apply(cloneErrorName, error, []) === "DataCloneError";
    } catch {
      // Only a native DOMException has this slot.
    }
    if (rejected) throw fail();
    throw error;
  }
}

function passiveDescriptor(value: object, key: string) {
  for (let object: object | null = value; object; object = Object.getPrototypeOf(object)) {
    if (types.isProxy(object)) return null;
    const slot = Object.getOwnPropertyDescriptor(object, key);
    if (slot) return slot;
  }
}

// Formatting a lazy V8 stack may reread name and message or run a custom
// formatter. Preserve ordinary traces without invoking application accessors.
function errorStack(value: object): string | undefined {
  const slot = Object.getOwnPropertyDescriptor(value, "stack");
  if (slot && "value" in slot) return typeof slot.value === "string" ? slot.value : undefined;
  const owner = slot?.get && stackGetters.get(slot.get);
  if (
    !owner ||
    Object.getOwnPropertyDescriptor(owner.global, "Error")?.value !== owner.Error ||
    passiveDescriptor(owner.Error, "prepareStackTrace") !== undefined
  )
    return;
  for (const field of ["name", "message"]) {
    const property = passiveDescriptor(value, field);
    if (property !== undefined && typeof property?.value !== "string") return;
  }
  const stack = Reflect.apply(slot.get!, value, []);
  return typeof stack === "string" ? stack : undefined;
}

export function exceptionStack(value: unknown) {
  if (!value || typeof value !== "object" || types.isProxy(value)) return;
  if (!types.isNativeError(value) && !exception.is(value)) return;
  try {
    return errorStack(value);
  } catch {
    // Stack formatting is optional and cannot replace the original error.
    return;
  }
}

// Stage a genuine Error so V8 preserves its subclass. Rust requests each
// observable field operation and the cause recurses through this graph.
function errorFields(
  source: object,
  target: Error,
  realm: Realm,
  visit: (value: unknown) => unknown,
) {
  let field = realm.get(source, "name");
  let action = rules.dui_message(op.READ_NAME, typeof field === "string" ? op.STRING : op.OTHER);
  while (action !== op.FINISH) {
    let fact = op.UNDEFINED;
    switch (action) {
      case op.SET_NAME:
        Object.defineProperty(target, "name", { value: field });
        break;
      case op.MESSAGE:
      case op.CAUSE: {
        const slot = Object.getOwnPropertyDescriptor(
          source,
          action === op.MESSAGE ? "message" : "cause",
        );
        fact = !slot ? op.UNDEFINED : "value" in slot ? op.DATA : op.ACCESSOR;
        field = slot?.value;
        break;
      }
      case op.STRINGIFY:
        Object.defineProperty(target, "message", { value: realm.apply(realm.concat, "", [field]) });
        break;
      case op.STACK:
        Object.defineProperty(target, "stack", { value: errorStack(source) });
        break;
      case op.SUBGRAPH:
        Object.defineProperty(target, "cause", { value: visit(field) });
        break;
      default:
        throw new Error("Invalid error serialization instruction.");
    }
    action = rules.dui_message(action, fact);
  }
}

export function clone(
  sender: Globals,
  input: unknown,
  options?: Transfer,
  dictionary = false,
  validation: number = op.VALIDATE,
): Packet {
  const realm = realms.get(sender)!;
  const { buffers: transfer, streams, listed } = transfers(realm, options, dictionary, validation);
  const writer = new Serializer();
  writer.writeHeader();
  transfer.forEach((buffer, id) => writer.transferArrayBuffer(id, buffer));
  let snapshots = 0;
  const seen = new Map<object, object>();
  // V8 has transfer slots for buffers only. Give each live stream one
  // identity in the staged graph, including as a key, value or root.
  const tokens = streams.map(({ handle }) => {
    const token = {};
    seen.set(handle, token);
    return token;
  });
  const native: object[] = [];
  const copied: object[] = [];
  const handles: object[] = [];
  const scope = validation === op.WINDOW_CLONE ? op.WINDOW_SERIALIZE : op.SERIALIZE;
  const objects: Holder[] = [];
  const fail = () => realm.dataError("Value cannot be cloned.");
  function visit(value: unknown): unknown {
    if (typeof value === "symbol" || typeof value === "function") throw fail();
    if (value === null || typeof value !== "object") return value;
    if (seen.has(value)) return seen.get(value);
    const kind = brand(value, listed);
    const keys = kind === op.RECORD ? Object.keys(value) : undefined;
    const action = rules.dui_message(scope, keys?.length === 0 ? op.EMPTY : kind);
    switch (action) {
      case op.COPY_HOST: {
        const token = {};
        seen.set(value, token);
        handles.push(token);
        try {
          copied.push(structuredClone(value));
        } catch {
          throw fail();
        }
        return token;
      }
      case op.KEEP_HANDLE: {
        const token = {};
        seen.set(value, token);
        tokens.push(token);
        native.push(value);
        return token;
      }
      case op.DEFER:
      case op.COPY: {
        // The base serializer retains view offsets, lengths and backing
        // store identity, including when another view is reached later.
        if (action === op.COPY) {
          try {
            writer.writeValue(value);
          } catch {
            throw fail();
          }
          ++snapshots;
        }
        seen.set(value, value);
        return value;
      }
      case op.READ_NAME: {
        const target = new Error();
        seen.set(value, target);
        errorFields(value, target, realm, visit);
        return target;
      }
      case op.ENTRIES: {
        const target = new Map();
        seen.set(value, target);
        const entries = Array.from(Map.prototype.entries.call(value));
        for (const [key, member] of entries) target.set(visit(key), visit(member));
        return target;
      }
      case op.VALUES: {
        const target = new Set();
        seen.set(value, target);
        const entries = Array.from(Set.prototype.values.call(value));
        for (const member of entries) target.add(visit(member));
        return target;
      }
      case op.PROPERTIES:
      case op.INDEXED: {
        const target = action === op.INDEXED ? [] : Object.create(null);
        // Preserve holes, including an empty tail with no enumerable keys.
        if (action === op.INDEXED) target.length = (value as unknown[]).length;
        seen.set(value, target);
        const source = action === op.PROPERTIES ? recordSource(value, fail) : value;
        if (source !== value) seen.set(source, target);
        for (const key of keys ?? Object.keys(value)) {
          if (!Object.hasOwn(source, key)) continue;
          Object.defineProperty(target, key, {
            enumerable: true,
            configurable: true,
            writable: true,
            value: visit(realm.get(source, key)),
          });
        }
        return target;
      }
      case op.FILE_ENTRIES: {
        const target = {};
        seen.set(value, target);
        const args = [];
        for (const entry of idl.implForWrapper(value)) {
          args.push(visit(idl.wrapperForImpl(entry)));
        }
        objects.push({ target, kind: action, args });
        return target;
      }
      case op.BYTES:
      case op.NAMED_BYTES:
      case op.DOM_ERROR: {
        const target = {};
        seen.set(value, target);
        const impl = idl.implForWrapper(value);
        const args =
          action === op.DOM_ERROR
            ? [impl.message, impl.name]
            : action === op.NAMED_BYTES
              ? [[impl._bytes], impl.name, { type: impl.type, lastModified: impl.lastModified }]
              : [[impl._bytes], { type: impl.type }];
        objects.push({ target, kind: action, args });
        return target;
      }
      default:
        throw fail();
    }
  }
  const value = visit(input);
  if (streams.length) checkStreams(realm, streams);
  try {
    writer.writeValue({ value, objects, tokens, handles });
    const reader = new Deserializer(writer.releaseBuffer());
    reader.readHeader();
    // Populate the reader's identity table and check that later views
    // fit their first-visit snapshot before committing any transfers.
    for (let i = 0; i < snapshots; ++i) reader.readValue();
    // Transfer only after the entire graph succeeded, including all
    // observable getters. Move even buffers absent from the message.
    const moved = moveHandles(transfer, streams);
    for (let i = 0; i < transfer.length; ++i)
      reader.transferArrayBuffer(i, moved[i] as ArrayBuffer);
    const {
      value: result,
      objects: copies,
      tokens: targets,
      handles: wrappers,
    } = reader.readValue() as Packet & {
      tokens: object[];
      handles: object[];
    };
    const packet: Packet = { value: result, objects: copies };
    if (targets.length || wrappers.length) {
      packet.moved = new Map(wrappers.map((target, i) => [target, copied[i]]));
      for (let i = 0; i < streams.length; i++)
        packet.moved.set(targets[i], moved[transfer.length + i]);
      if (native.length) packet.native = { targets: targets.slice(streams.length), values: native };
    }
    return packet;
  } catch {
    throw fail();
  }
}

export function bindSerialization(global: Globals) {
  const { File, Blob, DOMException, TypeError, Error } = global;
  const { get, apply } = global.Reflect;
  const concat = global.String.prototype.concat;
  realms.set(global, {
    get,
    apply,
    concat,
    TypeError,
    dataError(message) {
      // Calling the public constructor would repeat Web IDL conversions
      // through mutable globals, even though both arguments are strings.
      const error = {};
      exception.setup(error, global, [message, "DataCloneError"]);
      return Object.setPrototypeOf(error, DOMException.prototype) as DOMException;
    },
  });
  const stack = Object.getOwnPropertyDescriptor(new Error(), "stack")?.get;
  if (stack) stackGetters.set(stack, { global, Error });
  registerWasmChecks(checks, global.WebAssembly);
  registerRecordChecks(checks, global);
  platform.add(global.location);
  platform.add(global.performance);
  for (const { name, encoding } of codecs) {
    const mirror = get(global, name);
    if (mirror) checks.set(mirror.prototype, encoding);
  }
  for (const key of Object.getOwnPropertyNames(global.Intl)) {
    const proto = get(global.Intl, key)?.prototype;
    if (proto?.resolvedOptions) checks.set(proto, proto.resolvedOptions);
  }
  return (objects: Holder[], moved?: Map<object, object>) => {
    for (const { target, kind, args } of objects) {
      if (kind === op.FILE_ENTRIES) {
        // Indexed access requires the receiving realm's live proxy. Its
        // entries have already been installed earlier in this same graph.
        const list = fileList.create(global);
        const entries = idl.implForWrapper(list);
        for (const item of args) entries.push(idl.implForWrapper(item));
        (moved ??= new Map()).set(target, list);
        continue;
      }
      const [binding, proto] =
        kind === op.DOM_ERROR
          ? [exception, DOMException.prototype]
          : kind === op.NAMED_BYTES
            ? [file, File.prototype]
            : [blob, Blob.prototype];
      binding.setup(target, global, args);
      Object.setPrototypeOf(target, proto);
    }
    return moved;
  };
}
