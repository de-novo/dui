// Stands in for `node:v8` in the whole worker. V8 does not know the memory of WebAssembly, so the
// memory cap would not see what the document uses.
import type { HeapInfo } from "node:v8";
import vm from "node:vm";
import { heapCapBytes } from "../../browserless-execute/host/options.mts";
import { rules } from "../../browserless-execute/worker-rules.mts";
import { opened } from "./current.mts";

const v8 = process.getBuiltinModule("node:v8");
export const { Deserializer, promiseHooks, Serializer, setFlagsFromString } = v8;
// Only this context gets the function, never one of a page.
setFlagsFromString("--expose-gc");
const gc = vm.runInNewContext("gc") as () => void;
setFlagsFromString("--no-expose-gc");

/** Who began the collection that waits for its end. */
let parted: "checkpoint" | "document" | undefined;
function part(by: typeof parted) {
  if (!opened) return;
  // A page that can see its garbage go, in any realm, sees this collection too. What the document
  // uses depends on the page alone, so that comes at the same moments in each run. How close the
  // heap of V8 is to the cap does not.
  if (by === "checkpoint" && rules.dui_memory_fixed(false)) return;
  opened.part();
  parted = by;
}
function end() {
  if (parted) opened!.end();
  parted = undefined;
}
/** The document asks for it between two checkpoints. */
export function collect() {
  setImmediate(() => {
    if (parted) return;
    part("document");
    setImmediate(() => {
      if (parted !== "document") return;
      gc();
      end();
    });
  });
}
/**
 * The worker asks before it collects garbage and again after the last collection, with turns
 * between. Close to the cap, the document takes part in that.
 */
export function getHeapStatistics(): HeapInfo {
  const isLast = parted === "checkpoint";
  if (isLast) {
    // The worker may not have collected since the turn that a weak reference needs.
    gc();
    end();
  }
  const heap = v8.getHeapStatistics();
  heap.external_memory += opened?.used() ?? 0;
  if (!isLast && heap.used_heap_size + heap.external_memory >= heapCapBytes) {
    // One that the document began would end before this checkpoint has collected.
    end();
    part("checkpoint");
  }
  return heap;
}
