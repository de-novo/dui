// The VM owns live body values and the platform constructors. Only primitives
// and raw bytes enter the Rust multipart encoder. No host object crosses jobs.
import { types } from "node:util";
import urls from "whatwg-url/webidl2js-wrapper.js";
// @ts-expect-error jsdom does not declare its Web IDL bindings.
import blob from "jsdom/lib/generated/idl/Blob.js";
import form from "jsdom/lib/generated/idl/FormData.js";
// @ts-expect-error jsdom does not declare its Web IDL registry.
import idl from "jsdom/lib/generated/idl/utils.js";
import { window } from "../host/sandbox.mjs";
import { rules } from "../worker-rules.mts";

const { Blob: LocalBlob, File: LocalFile, FormData: LocalForm } = window;
const { Blob: NativeBlob, URLSearchParams: Params } = globalThis;
const serialize = window.URLSearchParams.prototype.toString;
const encoder = new TextEncoder();
const decoder = new TextDecoder();
type FileHandle = { name: string; type: string; _bytes: Uint8Array };
type Entry = { name: string; value: string | FileHandle };

function result(header: boolean) {
  const offset = rules.dui_multipart_bytes(header);
  const length = rules.dui_multipart_len(header);
  return new Uint8Array(rules.memory.buffer, offset, length);
}

function multipart(entries: Entry[]) {
  try {
    for (const { name, value } of entries) {
      const key = encoder.encode(name);
      const filename = encoder.encode(typeof value === "string" ? "" : value.name);
      const mime = encoder.encode(typeof value === "string" ? "" : value.type);
      const data = typeof value === "string" ? encoder.encode(value) : value._bytes;
      const length = key.length + filename.length + mime.length + data.byteLength;
      const pointer = rules.dui_multipart_buffer(length);
      if (!pointer) throw new RangeError("Multipart input buffer unavailable");
      const input = new Uint8Array(rules.memory.buffer, pointer, length);
      let offset = 0;
      for (const field of [key, filename, mime, data]) {
        input.set(field, offset);
        offset += field.byteLength;
      }
      if (
        !rules.dui_multipart_entry(
          key.length,
          filename.length,
          mime.length,
          typeof value !== "string",
        )
      )
        throw new RangeError("Multipart entry unavailable");
    }
    if (!rules.dui_multipart_finish()) throw new RangeError("Multipart output unavailable");
    const type = decoder.decode(result(true));
    // The native constructor copies the bytes before Rust releases them.
    return new NativeBlob([result(false)], { type });
  } finally {
    rules.dui_multipart_reset();
  }
}

// Web IDL converts a string immediately, while a FormData or URLSearchParams
// object stays live until Fetch extracts the body after dictionary conversion.
export function bodyHandle(value: unknown) {
  if (
    value == null ||
    types.isAnyArrayBuffer(value) ||
    ArrayBuffer.isView(value) ||
    value instanceof ReadableStream ||
    value instanceof NativeBlob ||
    value instanceof Params ||
    value instanceof FormData
  )
    return () => value;
  if (typeof value === "object" && !types.isProxy(value)) {
    if (form.is(value)) {
      const handle = idl.implForWrapper(value);
      if (idl.wrapperForImpl(handle) === value) return () => multipart(handle._entries);
    }
    if (blob.is(value)) {
      const handle = idl.implForWrapper(value);
      if (idl.wrapperForImpl(handle) === value)
        return () => new NativeBlob([handle._bytes], { type: handle.type });
    }
    if (urls.URLSearchParams.is(value))
      return () => new Params(Reflect.apply(serialize, value, []));
  }
  const text = Reflect.apply(String.prototype.concat, "", [value]);
  return () => text;
}

export function readBodiesForDocument(prototype: Request | Response) {
  const { blob, formData } = prototype;
  const members = {
    async blob(this: Request | Response) {
      const value = await blob.call(this);
      return new LocalBlob([await value.arrayBuffer()], { type: value.type });
    },
    async formData(this: Request | Response) {
      const form = await formData.call(this);
      const output = new LocalForm();
      for (const [name, value] of form) {
        output.append(
          name,
          typeof value === "string"
            ? value
            : new LocalFile([await value.arrayBuffer()], value.name, { type: value.type }),
        );
      }
      return output;
    },
  };
  for (const [key, value] of Object.entries(members))
    Object.defineProperty(prototype, key, {
      value,
      configurable: true,
      writable: true,
      enumerable: true,
    });
}
