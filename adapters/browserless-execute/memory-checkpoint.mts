import { getHeapStatistics } from "node:v8";
import type { Rules } from "./server-rules/exports.d.mts";

type MemoryRules = Pick<Rules, Extract<keyof Rules, `dui_memory_${string}`>>;
interface Entry {
  checkpoint: string;
  heapBytes: number;
  externalBytes: number;
  measuredBytes: number;
  rssBytes: number;
  capBytes: number;
}

// Only the host can sample V8 or yield to the worker's task boundary.
export function createMemoryCheckpoint(
  rules: MemoryRules,
  capBytes: number,
  collect: () => void,
  boundary: () => Promise<unknown>,
  entries: Entry[],
  fail: (entry: Entry) => void,
) {
  return async function memoryCheckpoint(checkpoint: string) {
    const turns = rules.dui_memory_turns(capBytes);
    if (!turns) return null;
    let pressure = false;
    for (let remaining = turns; remaining; remaining--) {
      if (rules.dui_memory_probe(remaining, pressure)) {
        const heap = getHeapStatistics();
        pressure = Boolean(
          rules.dui_memory_pressure(heap.used_heap_size, heap.external_memory, capBytes),
        );
      } else {
        pressure = true;
      }
      if (pressure) collect();
      await boundary();
    }
    const heap = getHeapStatistics();
    const entry = {
      checkpoint,
      heapBytes: heap.used_heap_size,
      externalBytes: heap.external_memory,
      measuredBytes: heap.used_heap_size + heap.external_memory,
      rssBytes: process.memoryUsage().rss,
      capBytes,
    };
    entries.push(entry);
    if (rules.dui_memory_exceeded(entry.measuredBytes, capBytes)) fail(entry);
    return entry;
  };
}
