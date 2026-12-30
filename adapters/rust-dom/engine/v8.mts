// Stands in for `node:v8` in the whole worker. V8 does not know the memory of WebAssembly, so the
// memory cap would not see what the document uses.
import type { HeapInfo } from "node:v8";
import { opened } from "./current.mts";

const v8 = process.getBuiltinModule("node:v8");
export const { Deserializer, promiseHooks, Serializer, setFlagsFromString } = v8;
export function getHeapStatistics(): HeapInfo {
  const heap = v8.getHeapStatistics();
  heap.external_memory += opened?.used() ?? 0;
  return heap;
}
