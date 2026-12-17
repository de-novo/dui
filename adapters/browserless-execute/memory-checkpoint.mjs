import { getHeapStatistics } from 'node:v8';

// Keep the same three host turns even when most of the heap is free. A
// promise continuation can allocate during a turn, so check again before
// the next one. Once under pressure, keep all remaining collection passes:
// V8 can account for discarded backing stores one collection late.
export function createMemoryCheckpoint(capBytes, collect, boundary, entries, fail) {
  return async function memoryCheckpoint(checkpoint) {
    if (!capBytes) return null;
    let pressure = false;
    for (let round = 0; round < 3; round++) {
      if (!pressure && round < 2) {
        const heap = getHeapStatistics();
        pressure = heap.used_heap_size + heap.external_memory >= capBytes;
      }
      // Only the final post-collection sample decides the cap, never an
      // intermediate reading that may include unreachable allocations.
      if (pressure || round === 2) collect();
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
    if (entry.measuredBytes > capBytes) fail(entry);
    return entry;
  };
}
