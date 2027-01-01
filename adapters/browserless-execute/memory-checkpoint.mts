import vm from "node:vm";
import { getHeapStatistics, setFlagsFromString } from "node:v8";
import type { Rules } from "./server-rules/exports.d.mts";

type MemoryRules = Pick<Rules, Extract<keyof Rules, `dui_memory_${string}`>>;
interface Entry {
  checkpoint: string;
  heapBytes: number;
  externalBytes: number;
  measuredBytes: number;
  rssBytes: number;
  capBytes: number;
  /** Whether garbage was collected first. If not, live memory can be lower. */
  collected: boolean;
}

// Only the temporary host context receives the hook. Restore the flag
// before either worker can create an application context.
function captureCollector(): () => void {
  setFlagsFromString("--expose-gc");
  try {
    return vm.runInNewContext("gc");
  } finally {
    setFlagsFromString("--no-expose-gc");
  }
}

export function monitorMemory(
  rules: MemoryRules,
  capBytes: number,
  boundary: () => Promise<unknown>,
  isFixed: (checkpoint: string) => boolean,
  fail: (entry: Entry, message: string) => never,
  /** Follows the collection of each turn. */
  collected?: (remaining: number, fixed: boolean) => void,
) {
  const collect = captureCollector();
  const checkpoints: Entry[] = [];
  let peak: Entry | Pick<Entry, "measuredBytes" | "checkpoint"> = {
    measuredBytes: 0,
    checkpoint: "none",
  };

  function memoryEvidence() {
    if (!capBytes) return undefined;
    return { measured: "v8-heap-used-plus-external", capBytes, peak, checkpoints };
  }

  async function memoryCheckpoint(checkpoint: string) {
    const turns = rules.dui_memory_turns(capBytes);
    if (!turns) return null;
    const fixed = isFixed(checkpoint);
    let pressure = false;
    for (let remaining = turns; remaining; remaining--) {
      if (rules.dui_memory_probe(remaining, pressure, fixed)) {
        const heap = getHeapStatistics();
        pressure = Boolean(
          rules.dui_memory_pressure(heap.used_heap_size, heap.external_memory, capBytes),
        );
      } else {
        pressure = true;
      }
      if (pressure) collect();
      collected?.(remaining, fixed);
      await boundary();
    }
    let heap = getHeapStatistics();
    const again = rules.dui_memory_recollections(
      rules.dui_memory_measured(heap.used_heap_size, heap.external_memory),
      capBytes,
      fixed,
    );
    for (let left = again; left; left--) collect();
    if (again) heap = getHeapStatistics();
    const entry = {
      checkpoint,
      heapBytes: heap.used_heap_size,
      externalBytes: heap.external_memory,
      measuredBytes: rules.dui_memory_measured(heap.used_heap_size, heap.external_memory),
      rssBytes: process.memoryUsage().rss,
      capBytes,
      collected: pressure || again > 0,
    };
    checkpoints.push(entry);
    if (rules.dui_memory_new_peak(entry.measuredBytes, peak.measuredBytes)) peak = entry;
    if (rules.dui_memory_exceeded(entry.measuredBytes, capBytes)) {
      fail(
        entry,
        `heap+external ${entry.measuredBytes} bytes exceeds ${capBytes} bytes at checkpoint ${checkpoint}`,
      );
    }
    return entry;
  }
  /**
   * The bytes in use after one more collection. V8 can count what was discarded one collection
   * late.
   */
  function bytesInUse(): number {
    collect();
    const heap = getHeapStatistics();
    return rules.dui_memory_measured(heap.used_heap_size, heap.external_memory);
  }
  return { bytesInUse, memoryCheckpoint, memoryEvidence };
}
