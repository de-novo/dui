// Stands in for `node:v8` in the whole worker. V8 does not know the memory of WebAssembly, so the
// memory cap would not see what the document uses.
import type { HeapInfo } from "node:v8";
import { heapCapBytes } from "../../browserless-execute/host/options.mts";
import { opened } from "./current.mts";

const v8 = process.getBuiltinModule("node:v8");
export const { Deserializer, promiseHooks, Serializer, setFlagsFromString } = v8;
let parted = false;
/**
 * The worker asks before it collects garbage and again after the last collection, with turns
 * between. Close to the cap, the document takes part in that.
 */
export function getHeapStatistics(): HeapInfo {
  const ended = parted;
  if (ended) opened!.end();
  parted = false;
  const heap = v8.getHeapStatistics();
  heap.external_memory += opened?.used() ?? 0;
  const isNear = heap.used_heap_size + heap.external_memory >= heapCapBytes;
  if (opened && isNear && !ended && !opened.watchesGarbage()) {
    opened.part();
    parted = true;
  }
  return heap;
}
