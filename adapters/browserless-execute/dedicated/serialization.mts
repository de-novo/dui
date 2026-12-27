// Native structuredClone has no visibility into the DOM registry used
// by a Window. Stage the graph once, without reading getters twice. A
// private list of object identities cannot be forged by message payloads.
import { types } from "node:util";
import urls from "whatwg-url/webidl2js-wrapper.js";
// @ts-expect-error jsdom does not publish declarations for its registry.
import idl from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error jsdom does not publish declarations for Blob handles.
import blob from "jsdom/lib/generated/idl/Blob.js";
// @ts-expect-error jsdom does not publish declarations for File handles.
import file from "jsdom/lib/generated/idl/File.js";
import exception from "jsdom/lib/generated/idl/DOMException.js";
import { messages as op, rules } from "../worker-rules.mts";
import { transfers } from "./transfers.mts";
import type { Globals, Transfer } from "./messages.mts";

type Holder = { target: object; kind: number; args: unknown[] };
export type Packet = { value: unknown; objects: Holder[] };

function brand(value: object): number {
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
    types.isArgumentsObject(value) ||
    types.isSharedArrayBuffer(value)
  )
    return op.UNCLONEABLE;
  if (Array.isArray(value)) return op.ARRAY;
  if (types.isMap(value)) return op.MAP;
  if (types.isSet(value)) return op.SET;
  if (file.is(value)) return op.FILE;
  if (blob.is(value)) return op.BLOB;
  if (exception.is(value)) return op.EXCEPTION;
  if (idl.implForWrapper(value) || urls.URL.is(value) || urls.URLSearchParams.is(value))
    return op.PLATFORM;
  if (
    types.isAnyArrayBuffer(value) ||
    types.isArrayBufferView(value) ||
    types.isDate(value) ||
    types.isRegExp(value) ||
    types.isBoxedPrimitive(value) ||
    types.isNativeError(value)
  )
    return op.NATIVE;
  return op.RECORD;
}

export function clone(
  sender: Globals,
  input: unknown,
  options?: Transfer,
  dictionary = false,
): Packet {
  const transfer = transfers(sender, options, dictionary);
  const seen = new Map<object, object>();
  const objects: Holder[] = [];
  const fail = () => new sender.DOMException("Value cannot be cloned.", "DataCloneError");
  function visit(value: unknown): unknown {
    if (typeof value === "symbol" || typeof value === "function") throw fail();
    if (value === null || typeof value !== "object") return value;
    if (seen.has(value)) return seen.get(value);
    const action = rules.dui_message(op.SERIALIZE, brand(value));
    switch (action) {
      case op.COPY:
        return value;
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
        for (const key of Object.keys(value)) {
          if (!Object.hasOwn(value, key)) continue;
          Object.defineProperty(target, key, {
            enumerable: true,
            configurable: true,
            writable: true,
            value: visit(Reflect.get(value, key)),
          });
        }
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
  try {
    return structuredClone({ value, objects }, { transfer });
  } catch (error) {
    if (error instanceof DOMException) throw new sender.DOMException(error.message, error.name);
    throw error;
  }
}

export function attachments(global: Globals) {
  const { File, Blob, DOMException } = global;
  return (objects: Holder[]) => {
    for (const { target, kind, args } of objects) {
      const [binding, proto] =
        kind === op.DOM_ERROR
          ? [exception, DOMException.prototype]
          : kind === op.NAMED_BYTES
            ? [file, File.prototype]
            : [blob, Blob.prototype];
      Object.setPrototypeOf(target, proto);
      binding.setup(target, global, args);
    }
  };
}
