// One document lifecycle. Keep the page and its event queue alive across the
// ordered commands, using the same settlement and resource checks throughout.
import { documentScriptObserver } from "../document/mutation-handles.mts";
import { memoryCheckpoint } from "../host/memory.mts";
import { followMode } from "../host/options.mts";
import { hostTaskBoundary } from "../time/instant-host.mts";
import { executionResult, writeResult } from "../report/result.mjs";
import { runDocument as runScripts } from "./document-run.mjs";
import { followServer } from "./follow.mts";
import { bindReplay } from "./replay.mts";
import { driveRouteProbe, settleDocument, settlingProgress } from "./replay-observations.mts";
import { signIn } from "./sign-in.mts";

export async function runDocument(dialog: unknown) {
  const replay = bindReplay();
  await runScripts(dialog);
  const progress = settlingProgress();
  await settleDocument(progress);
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
