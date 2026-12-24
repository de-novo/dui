// Leaving with step C: `node:util/types`, by the tags the language gives every value.
import { withAbsent } from "./host.cts";

const tag = (value: unknown): string => Object.prototype.toString.call(value).slice(8, -1);

const exported = withAbsent("util/types", {
  isArrayBuffer: (value: unknown) => tag(value) === "ArrayBuffer",
  isSharedArrayBuffer: (value: unknown) => tag(value) === "SharedArrayBuffer",
  isAnyArrayBuffer: (value: unknown) =>
    tag(value) === "ArrayBuffer" || tag(value) === "SharedArrayBuffer",
  isArrayBufferView: (value: unknown) => ArrayBuffer.isView(value),
  isTypedArray: (value: unknown) => ArrayBuffer.isView(value) && tag(value) !== "DataView",
  isUint8Array: (value: unknown) => tag(value) === "Uint8Array",
  isDataView: (value: unknown) => tag(value) === "DataView",
  isPromise: (value: unknown) => tag(value) === "Promise",
  isDate: (value: unknown) => tag(value) === "Date",
  isRegExp: (value: unknown) => tag(value) === "RegExp",
  isMap: (value: unknown) => tag(value) === "Map",
  isSet: (value: unknown) => tag(value) === "Set",
  isNativeError: (value: unknown) => tag(value) === "Error",
  isAsyncFunction: (value: unknown) =>
    tag(value) === "AsyncFunction" || tag(value) === "AsyncGeneratorFunction",
  isGeneratorFunction: (value: unknown) =>
    tag(value) === "GeneratorFunction" || tag(value) === "AsyncGeneratorFunction",
  /** The language gives no way to tell a proxy from its target. */
  isProxy: () => false,
});
export = exported;
