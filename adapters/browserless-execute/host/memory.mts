// The heap cap: memory checkpoints and the report written when one exceeds the cap.
// Import this module before the document exists: the GC hook must not reach its context.
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { monitorMemory } from "../memory-checkpoint.mts";
import { rules as memoryRules } from "../worker-rules.mts";
import { followMode, heapCapBytes, out, started } from "./options.mts";
import { hostTaskBoundary } from "../time/instant-host.mts";
import { callBackCollected } from "./realms.mts";
import { wallClockNow } from "./wall-clock.mts";

/** Ends the process with a report that names why. The page cannot catch it. */
export function endRun(code: string, error: Record<string, unknown>): never {
  mkdirSync(path.dirname(out), { recursive: true });
  const report = {
    completedWithoutFatalError: false,
    failure: { code, error },
    memory: memoryEvidence(),
    metrics: {
      wallMs: Math.round((wallClockNow() - started) * 100) / 100,
      rssBytes: process.memoryUsage().rss,
      maxRssBytes: process.resourceUsage().maxRSS * 1024,
    },
  };
  writeFileSync(out, `${JSON.stringify(report)}\n`);
  process.exit(0);
}

export const { bytesInUse, memoryEvidence, memoryCheckpoint } = monitorMemory(
  memoryRules,
  heapCapBytes,
  hostTaskBoundary,
  (checkpoint) => Boolean(memoryRules.dui_memory_fixed(followMode && checkpoint === "output")),
  (entry, message) =>
    endRun("memory-cap-exceeded", {
      name: "MemoryCapExceeded",
      message,
      measuredBytes: entry.measuredBytes,
      capBytes: entry.capBytes,
      checkpoint: entry.checkpoint,
    }),
  callBackCollected,
);
