// A Worker has its own module map. Resolve real built artifacts in the
// document's existing file sandbox and record each dependency of this run.
import vm from "node:vm";
import { insideRoot, readArtifact, servedContentType } from "../host/artifacts.mjs";
import { sha256Hex } from "../host/digest.mjs";
import { network } from "../network/ledger.mts";
import { readBlobScript } from "../network/blob-urls.mts";
import { executedOrigin, resolveLocal } from "../network/served-resources.mts";
import { classifyWorker, rules, workerScriptFailures, workers as op } from "../worker-rules.mts";

// Anything can be thrown by the application. Classify only the loader's
// own exceptions, without reading properties or walking a thrown prototype.
class LoadIssue extends Error {
  static #kinds = new WeakMap<object, typeof LoadIssue>();
  constructor(message: string) {
    super(message);
    LoadIssue.#kinds.set(this, new.target);
  }
  static override [Symbol.hasInstance](value: unknown) {
    return value !== null && typeof value === "object" && LoadIssue.#kinds.get(value) === this;
  }
}
export class NoScript extends LoadIssue {}
export class Unavailable extends LoadIssue {}

// The failed import produced no code to run. Keep the caller's trace for
// the new DOMException without consulting an application stack formatter.
const importFailures = new WeakMap<object, string>();
export function importFailure(error: DOMException) {
  const trace = new Error().stack;
  if (trace) importFailures.set(error, trace);
  return error;
}

export function importFailureTrace(error: unknown) {
  if (error && typeof error === "object") return importFailures.get(error);
}

function source(
  scope: vm.Context,
  url: URL,
  entry: boolean,
  workerId: number,
  classic = false,
): string {
  const fact = { type: entry ? "Worker" : "worker-import", url: url.href, workerId };
  const blob = readBlobScript(scope, url, fact, entry && classic);
  if (blob) {
    if (blob.source !== undefined) return blob.source;
    throw blob.unavailable ? new Unavailable(blob.reason) : new NoScript(blob.reason);
  }
  let file: string | null | undefined;
  let step = op.SCRIPT_ORIGIN;
  while (step !== op.SCRIPT_READ) {
    let passes = false;
    if (step === op.SCRIPT_ORIGIN) {
      const known = classifyWorker(op.SCHEME, url.protocol) !== op.REJECT;
      passes = known && url.origin === executedOrigin();
    } else if (step === op.SCRIPT_FILE) {
      // Never request a live server from a worker.
      file = resolveLocal(url.href, true, "worker", () => null);
      passes = !!file && insideRoot(file);
    } else passes = classifyWorker(op.SCRIPT_MIME, servedContentType(file!) ?? "") === op.ACCEPT;
    step = rules.dui_worker_script(step, passes);
    const failure = workerScriptFailures[step];
    if (!failure) continue;
    if (failure.reason === null) throw new Unavailable(failure.message);
    network.failed.push({ ...fact, reason: failure.reason });
    throw new NoScript(failure.message + (step === op.SCRIPT_MISSING ? url.href : ""));
  }
  const bytes = readArtifact(file!);
  network.answered.push({ ...fact, source: "local-file", file: file!, sha256: sha256Hex(bytes) });
  return new TextDecoder().decode(bytes);
}

export function scripts(
  scope: vm.Context,
  entry: URL,
  workerId: number,
  unavailable: (reason: Unavailable) => void,
) {
  const Type = scope.TypeError as TypeErrorConstructor;
  const modules = new Map<string, vm.SourceTextModule>();
  const evaluations = new WeakMap<vm.SourceTextModule, Promise<void>>();
  let linking = Promise.resolve();
  function checkType(type: string | undefined) {
    if (type === undefined) return;
    if (classifyWorker(op.IMPORT_TYPE, type) === op.BLOCK)
      throw new Unavailable("non-JavaScript worker import");
    throw new NoScript("Invalid worker module type.");
  }
  function resolve(request: string, parent: string) {
    if (classifyWorker(op.SPECIFIER, request) !== op.ACCEPT)
      throw new NoScript("Worker import requires a URL or relative path.");
    try {
      return new URL(request, parent);
    } catch {
      throw new NoScript("Invalid worker module URL.");
    }
  }
  const link: vm.ModuleLinker = (request, parent, options) => {
    checkType(options.attributes?.type);
    return load(resolve(request, parent.identifier), false);
  };
  async function dynamic(request: string, parent: string, type: string | undefined) {
    try {
      checkType(type);
      const child = load(resolve(request, parent), false);
      await evaluate(child);
      return child;
    } catch (reason) {
      if (reason instanceof Unavailable) unavailable(reason);
      if (reason instanceof NoScript || reason instanceof Unavailable)
        throw new Type(reason.message);
      throw reason;
    }
  }
  function load(url: URL, initial: boolean) {
    const existing = modules.get(url.href);
    if (existing) return existing;
    const module = new vm.SourceTextModule(source(scope, url, initial, workerId), {
      context: scope,
      identifier: url.href,
      initializeImportMeta(meta) {
        meta.url = url.href;
      },
      importModuleDynamically(request, parent, attributes) {
        return dynamic(request, parent.identifier, attributes?.type);
      },
    });
    modules.set(url.href, module);
    return module;
  }
  function evaluate(module: vm.SourceTextModule, started?: () => void) {
    // SourceTextModule.link traverses the full static graph including
    // cycles. Concurrent dynamic imports share a single evaluation.
    const existing = evaluations.get(module);
    if (existing) return existing;
    // Keep overlapping link traversals apart. Evaluation can await a
    // dynamic import and must never hold the graph's linking queue.
    const linked = linking.then(async () => {
      if (module.status === "unlinked") await module.link(link);
      if (module.status === "errored") throw module.error;
    });
    linking = linked.catch(() => {});
    const promise = linked.then(() => {
      const evaluation = module.evaluate();
      started?.();
      return evaluation;
    });
    evaluations.set(module, promise);
    return promise;
  }
  function classicOptions(url: URL): vm.RunningScriptOptions & vm.ScriptOptions {
    return {
      filename: url.href,
      displayErrors: false,
      importModuleDynamically(request, _parent, attributes) {
        return dynamic(request, url.href, attributes?.type);
      },
    };
  }
  return {
    start(module: boolean, started: () => void) {
      if (module) return evaluate(load(entry, true), started);
      const code = source(scope, entry, true, workerId, true);
      // An entry parse failure aborts worker startup. A SyntaxError thrown
      // by a running script is a runtime exception and can leave listeners.
      let script: vm.Script;
      try {
        script = new vm.Script(code, classicOptions(entry));
      } catch {
        throw new NoScript("Worker entry script could not be parsed.");
      }
      script.runInContext(scope, { displayErrors: false });
    },
    importClassic(url: URL) {
      // A caught import parse error must belong to the worker's realm.
      vm.runInContext(source(scope, url, false, workerId), scope, classicOptions(url));
    },
    timer(code: string) {
      vm.runInContext(code, scope, classicOptions(entry));
    },
  };
}
