// The document worker on the DOM in Rust (`crates/dui-dom`). Only a developer build has it:
// `DUI_RUST_DOM=1` for `crates/dui-render-browserless/build.rs`. It takes the arguments of
// `adapters/browserless-execute/worker.mjs` and writes the part of its result that is built. A page
// that uses anything else ends the run with the name of the missing API.
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import vm from "node:vm";
import wasm from "dui-dom.wasm";
import { fixRealmClock } from "../browserless-execute/clock.mts";
import { createSeededPrng } from "../browserless-execute/determinism.mts";
import {
  artifactReads,
  html,
  insideRoot,
  readArtifact,
  state,
} from "../browserless-execute/host/artifacts.mjs";
import { endWithCaller } from "../browserless-execute/host/caller.mts";
import {
  baseUrl,
  fixedNow,
  followMode,
  heapCapBytes,
  measurementsPath,
  out,
  root,
  seed,
  servedMode,
  width,
} from "../browserless-execute/host/options.mts";
import { rules } from "../browserless-execute/worker-rules.mts";
import { monitorMemory } from "../browserless-execute/memory-checkpoint.mts";
import { pageModules } from "./modules.mts";
import { createDocument } from "./objects.mts";

endWithCaller();
const missing = (what: string) => new Error(`the Rust DOM has no ${what}`);
let failure: unknown;
/** Ends the run at its first failure, also if the page goes on. */
const fail = (error: unknown) => {
  failure ??= error;
  process.exitCode = 1;
};
process.on("exit", () => failure !== undefined && console.error(failure));
process.on("unhandledRejection", fail);
process.on("uncaughtException", fail);

for (const [selected, what] of [
  [servedMode || followMode, "page of a running server"],
  [measurementsPath, "answers of a layout"],
] as const) {
  if (selected) throw missing(what);
}
// What the state declares and nothing here reads would be lost without a word.
const { environment = {}, ...others } = state as { environment?: Record<string, object> };
for (const [name, value] of Object.entries({ ...others, ...environment })) {
  const empty = value === null || value === false || !Object.keys(Object(value)).length;
  // Each API that reads one of these is missing, except the session storage.
  if (["sessionStorage", "storage", "language"].includes(name)) continue;
  if (!empty || typeof value === "number") throw missing(`use of the state's ${name}`);
}
const { memoryCheckpoint, memoryEvidence } = monitorMemory(
  rules,
  heapCapBytes,
  () => new Promise((resolve) => setImmediate(resolve)),
  () => true,
  (_, message) => {
    throw new Error(message);
  },
);

const realm = vm.createContext();
const page = vm.runInContext("globalThis", realm);
const ask = createDocument(wasm, realm, {
  file(name) {
    const file = path.join(root, path.posix.normalize(name));
    try {
      return insideRoot(file) ? readArtifact(file, "utf8", "asset") : null;
    } catch {
      return null;
    }
  },
  threw: fail,
  refused: fail,
});
// Node's own implementations, which are no part of a document.
Object.assign(
  page,
  { AbortController, Blob, FormData, Headers, ReadableStream, Request, Response, TextEncoder },
  { URL, URLSearchParams, queueMicrotask, reportError: fail },
);
fixRealmClock(page, () => fixedNow + (ask("now") as number));
page.Math.random = createSeededPrng(seed).random;

const modules = pageModules(realm, root, baseUrl);
/** Runs every queued task with its microtasks. */
async function settle() {
  await modules.settle();
  for (let left = 10_000; ask("task"); left--) {
    if (left === 0) throw missing("end for a page that never settles");
    await modules.settle();
  }
  if (failure !== undefined) throw failure;
}

try {
  const scripts = ask("open", html, baseUrl, width) as string;
  const session = environment.sessionStorage ?? {};
  for (const [key, value] of Object.entries(session)) ask("seed", key, String(value));
  await memoryCheckpoint("document-loaded");
  for (const script of scripts.split("\n").filter(Boolean)) await modules.evaluate(script);
  await memoryCheckpoint("document-scripts");
  await settle();
  await memoryCheckpoint("output");
  const { location, elementCount, ...document } = JSON.parse(ask("report") as string);
  const result = {
    completedWithoutFatalError: true,
    settled: true,
    settledUrl: location.href,
    location,
    modules: modules.files(),
    ...document,
    artifactReads: [...artifactReads.values()],
    metrics: { elementCount },
    memory: memoryEvidence(),
  };
  mkdirSync(path.dirname(out), { recursive: true });
  writeFileSync(out, `${JSON.stringify(result)}\n`);
} catch (error) {
  // An earlier failure is the cause of what a page throws after it.
  fail(error);
}
