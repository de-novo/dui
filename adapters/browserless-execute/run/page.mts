// One document lifecycle. Keep the page and its event queue alive across the
// ordered commands, using the same settlement and resource checks throughout.
import path from "node:path";
import { observeMount } from "../document/mount-handles.mts";
import { documentScriptObserver } from "../document/mutation-handles.mts";
import { archivedClassicBoot } from "../document/observations.mts";
import { assetPrefix, moduleLoadError, readArtifact, state } from "../host/artifacts.mjs";
import { serializeError, setModuleError } from "../host/error-handles.mts";
import { memoryCheckpoint } from "../host/memory.mts";
import {
  bootstrapPath,
  documentScriptsMode,
  entryOverride,
  followMode,
  servedMode,
  shellClassicScriptsMode,
} from "../host/options.mts";
import { define, window } from "../host/sandbox.mjs";
import { hostTaskBoundary } from "../time/instant-host.mts";
import { executionResult, writeResult } from "../report/result.mjs";
import { documentScriptCounts } from "../scripts/classic-scripts.mjs";
import {
  documentLifecyclePlan,
  executeDocumentLifecycle,
  type LifecyclePlan,
} from "../scripts/lifecycle.mjs";
import { page, rules } from "../worker-rules.mts";
import { followServer, hearServer } from "./follow.mts";
import { takeOpeningWords } from "./opening-words.mts";
import { bindReplay } from "./replay.mts";
import { driveRouteProbe, settleDocument, settlingProgress } from "./replay-observations.mts";
import { signIn } from "./sign-in.mts";

const start = page.startup;

function startupInput() {
  return (
    (bootstrapPath ? start.BOOTSTRAP : 0) |
    (documentScriptsMode ? start.DOCUMENT_SCRIPTS : 0) |
    (archivedClassicBoot ? start.ARCHIVED : 0) |
    (entryOverride ? start.OVERRIDE : 0) |
    (assetPrefix ? start.MOUNTED : 0) |
    (servedMode ? start.SERVED : 0) |
    (shellClassicScriptsMode ? start.SHELL : 0)
  );
}

function scriptsFound(plan: LifecyclePlan | null) {
  const has = (kind: string) => plan?.entries.some((entry) => entry.kind === kind);
  return (
    (has("module") ? start.HAS_MODULE : 0) |
    (has("classic") ? start.HAS_CLASSIC : 0) |
    (documentScriptCounts.external > 0 ? start.RAN_EXTERNAL : 0)
  );
}

// Rust orders the bootstrap, the document scripts and the module graph, which share one document
// lifecycle. Each step runs in this realm. A failure is evidence, not a crash.
async function startDocument(dialog?: { activate(): void } | null) {
  try {
    let plan: LifecyclePlan | null = null;
    let step = rules.dui_startup_begin(startupInput());
    while (step !== start.DONE) {
      let answer = 0;
      switch (step) {
        case start.CHECK_LOADED:
          answer = Number(window.document.readyState === "complete");
          break;
        case start.AWAIT_LOAD:
          // The document loads its own styles through the local interceptor. No measurement of
          // the application may race them. The execution watchdog bounds the wait.
          await new Promise((resolve) => {
            window.addEventListener("load", resolve, { once: true });
          });
          break;
        case start.REPORT_LOADED:
          await memoryCheckpoint("document-loaded");
          break;
        case start.CHECK_DEFERRED:
          answer = Number(!!state._duiDeferredScripts);
          break;
        case start.RUN_BOOTSTRAP:
          // Build tools that emit hydration data can supply it here without changing the executor.
          define("__browserlessState", state);
          window.eval(readArtifact(path.resolve(bootstrapPath!), "utf8", "bootstrap"));
          break;
        case start.OBSERVE_MOUNT:
          // An archived document can start its entire client graph inside a classic script. Its
          // first mount may precede the next task boundary.
          observeMount();
          break;
        case start.PLAN:
          plan = documentLifecyclePlan();
          answer = Number(!!plan);
          break;
        case start.REPLACE_ENTRY:
          plan!.overrideEntry = {
            script: null,
            kind: "module",
            scheduling: "deferred",
            external: false,
            inlineSource: null,
            moduleSrc: entryOverride!,
            moduleIndex: -1,
          };
          plan!.skipDocumentModules = true;
          break;
        case start.RUN_SCRIPTS:
          await executeDocumentLifecycle(plan!);
          break;
        case start.OPEN_DIALOG:
          dialog?.activate();
          break;
        case start.REPORT_SCRIPTS:
          await memoryCheckpoint("document-scripts");
          break;
        case start.CHECK_ENTRY:
          answer = scriptsFound(plan);
          break;
        default: {
          const failures: Readonly<Record<number, string>> = page.failures;
          const message = failures[step];
          throw step === start.FAIL_MOUNTED ? moduleLoadError(message) : new Error(message);
        }
      }
      step = rules.dui_startup_next(answer);
    }
  } catch (error) {
    setModuleError(serializeError(error, { type: "module-error" }));
  }
}

export async function runDocument(dialog: Parameters<typeof startDocument>[0]) {
  const replay = bindReplay();
  await startDocument(dialog);
  const progress = settlingProgress();
  await settleDocument(progress);
  await takeOpeningWords(progress);
  if (servedMode && !followMode) await hearServer(progress);
  await signIn(progress);
  await memoryCheckpoint("settled");
  await driveRouteProbe(progress);
  let observations = replay ? await replay(progress) : undefined;
  await memoryCheckpoint("probe-complete");
  await hostTaskBoundary();
  await memoryCheckpoint("before-serialization");
  function result() {
    const output = executionResult(dialog, progress);
    // A follow write after a server edit did not execute these actions.
    // Leave its facts absent so Rust opens a fresh page for the new build.
    if (observations) {
      Object.assign(output, observations());
      observations = undefined;
    }
    return output;
  }
  if (followMode) {
    await followServer(progress, (file) => writeResult(result(), false, file));
  } else {
    documentScriptObserver?.disconnect();
    await writeResult(result());
  }
}
