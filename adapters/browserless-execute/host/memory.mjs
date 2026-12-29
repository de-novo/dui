// The heap cap: forced-GC checkpoints and the report written when one exceeds the cap.
// Import this module before the document exists: the GC hook must not reach its context.
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { setFlagsFromString } from 'node:v8';
import vm from 'node:vm';
import { createMemoryCheckpoint } from '../memory-checkpoint.mts';
import { rules as memoryRules } from '../worker-rules.mts';
import { heapCapBytes, out, started } from './options.mjs';
import { hostTaskBoundary } from './task-boundary.mjs';
import { wallClockNow } from './wall-clock.mts';

// V8 exposes its GC hook only to contexts created while the flag is on. Capture the hook
// in a host-only context, then turn the flag back off before the document context exists.
setFlagsFromString('--expose-gc');
const gcHookContext = vm.createContext({});
const collectGarbageNow = vm.runInContext('gc', gcHookContext);
setFlagsFromString('--no-expose-gc');

const memoryCheckpoints = [];
export function memoryEvidence() {
  if (!heapCapBytes) return undefined;
  const peak = memoryCheckpoints.reduce(
    (largest, entry) => (entry.measuredBytes > largest.measuredBytes ? entry : largest),
    { measuredBytes: 0, checkpoint: 'none' },
  );
  return {
    measured: 'v8-heap-used-plus-external-after-forced-gc',
    capBytes: heapCapBytes,
    peak,
    checkpoints: memoryCheckpoints,
  };
}
function writeMemoryCapFailure(entry) {
  mkdirSync(path.dirname(out), { recursive: true });
  const report = {
    completedWithoutFatalError: false,
    failure: {
      code: 'memory-cap-exceeded',
      error: {
        name: 'MemoryCapExceeded',
        message: `heap+external ${entry.measuredBytes} bytes exceeds ${entry.capBytes} bytes at checkpoint ${entry.checkpoint}`,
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
}
export const memoryCheckpoint = createMemoryCheckpoint(
  memoryRules,
  heapCapBytes, collectGarbageNow, hostTaskBoundary,
  memoryCheckpoints, writeMemoryCapFailure,
);
