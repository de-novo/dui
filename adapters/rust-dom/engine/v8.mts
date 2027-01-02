// Stands in for `node:v8` in the whole worker. V8 does not know the memory of WebAssembly, so the
// memory cap would not see what the document uses.
import type { HeapInfo } from "node:v8";
import vm from "node:vm";
import { heapCapBytes } from "../../browserless-execute/host/options.mts";
import { rules } from "../../browserless-execute/worker-rules.mts";
import type { Document } from "../objects.mts";
import { live } from "./current.mts";

const v8 = process.getBuiltinModule("node:v8");
export const { Deserializer, promiseHooks, Serializer, setFlagsFromString } = v8;
// Only this context gets the function, never one of a page.
setFlagsFromString("--expose-gc");
const gc = vm.runInNewContext("gc") as () => void;
setFlagsFromString("--no-expose-gc");

const own = vm.createContext({}, { microtaskMode: "afterEvaluate" });
const nothing = new vm.Script("0");
/**
 * V8 keeps the target of each new weak reference until the task ends, or until a checkpoint of
 * microtasks. Another context has one of its own, so nothing of a page runs here.
 */
const forgetTargets = () => nothing.runInContext(own);

/** A collection waits for its end. */
let parted: Document[] = [];
function part() {
  parted = [...live];
  for (const own of parted) own.part();
}
function end() {
  for (const own of parted) own.end();
  parted = [];
}
/**
 * The document asks for it between two checkpoints. A page that can see its garbage go, in any
 * realm, sees this collection too. What the document uses depends on the page alone, so it comes at
 * the same moment in each run. All of it is in one turn: with another turn between, V8 could
 * collect before that at a moment of its own.
 */
export function collect() {
  setImmediate(() => {
    if (parted.length) return;
    part();
    forgetTargets();
    gc();
    end();
  });
}
/**
 * The worker asks before it collects garbage and again after the last collection, with turns
 * between. Close to the cap, the document takes part in that.
 */
export function getHeapStatistics(): HeapInfo {
  const isLast = parted.length > 0;
  if (isLast) {
    // The worker may not have collected since the turn that a weak reference needs.
    gc();
    end();
  }
  const heap = v8.getHeapStatistics();
  for (const own of live) heap.external_memory += own.used();
  // How close the heap is to the cap depends on the garbage in it, and so not on the page alone.
  const isClose = heap.used_heap_size + heap.external_memory >= heapCapBytes;
  if (!isLast && isClose && !rules.dui_memory_fixed(false)) part();
  return heap;
}
