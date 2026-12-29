// The heap cap: forced-GC checkpoints and the report written when one exceeds the cap.
// Import this module before the document exists: the GC hook must not reach its context.
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { monitorMemory } from "../memory-checkpoint.mts";
import { rules as memoryRules } from "../worker-rules.mts";
import { heapCapBytes, out, started } from "./options.mts";
import { hostTaskBoundary } from "../time/instant-host.mts";
import { wallClockNow } from "./wall-clock.mts";

export const { memoryEvidence, memoryCheckpoint } = monitorMemory(
  memoryRules,
  heapCapBytes,
  hostTaskBoundary,
  (entry, message) => {
    mkdirSync(path.dirname(out), { recursive: true });
    const report = {
      completedWithoutFatalError: false,
      failure: {
        code: "memory-cap-exceeded",
        error: {
          name: "MemoryCapExceeded",
          message,
          measuredBytes: entry.measuredBytes,
          capBytes: entry.capBytes,
          checkpoint: entry.checkpoint,
        },
      },
      memory: memoryEvidence(),
      metrics: {
        wallMs: Math.round((wallClockNow() - started) * 100) / 100,
        rssBytes: process.memoryUsage().rss,
        maxRssBytes: process.resourceUsage().maxRSS * 1024,
      },
    };
    writeFileSync(out, `${JSON.stringify(report)}\n`);
    process.exit(0);
  },
);
