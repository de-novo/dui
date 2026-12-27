// A Worker has its own module map. Resolve real built artifacts in the
// document's existing file sandbox and record each dependency of this run.
import vm from "node:vm";
import { insideRoot, readArtifact, servedContentType } from "../host/artifacts.mjs";
import { sha256Hex } from "../host/digest.mjs";
import { network } from "../network/ledger.mjs";
import { executedOrigin, resolveLocal } from "../network/served-resources.mjs";
import { classifyWorker, workers as op } from "../worker-rules.mts";

export class NoScript extends Error {}
export class Unavailable extends Error {}

function source(url: URL, entry: boolean, workerId: number): string {
  const fact = { type: entry ? "Worker" : "worker-import", url: url.href, workerId };
  if (classifyWorker(op.SCHEME, url.protocol) === op.REJECT || url.origin !== executedOrigin()) {
    throw new Unavailable("unsupplied worker script");
  }
  // Never request a live server from a worker.
  const file = resolveLocal(url.href, true, "worker", () => null);
  if (!file || !insideRoot(file)) {
    network.failed.push({ ...fact, reason: "worker-script-missing" });
    throw new NoScript("No local worker script at " + url.href);
  }
  if (classifyWorker(op.SCRIPT_MIME, servedContentType(file) ?? "") !== op.ACCEPT) {
    network.failed.push({ ...fact, reason: "worker-script-type" });
    throw new NoScript("Worker script requires a JavaScript MIME type.");
  }
  const bytes = readArtifact(file);
  network.answered.push({ ...fact, source: "local-file", file, sha256: sha256Hex(bytes) });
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
    if (options.attributes?.type) throw new Unavailable("non-JavaScript worker import");
    return load(resolve(request, parent.identifier), false);
  };
  async function dynamic(request: string, parent: string, type: string | undefined) {
    try {
      if (type) throw new Unavailable("non-JavaScript worker import");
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
    const module = new vm.SourceTextModule(source(url, initial, workerId), {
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
  function evaluate(module: vm.SourceTextModule) {
    // SourceTextModule.link traverses the full static graph including
    // cycles. Concurrent dynamic imports share a single evaluation.
    const existing = evaluations.get(module);
    if (existing) return existing;
    const promise = (async () => {
      if (module.status === "unlinked") await module.link(link);
      await module.evaluate();
    })();
    evaluations.set(module, promise);
    return promise;
  }
  function classic(url: URL, initial: boolean) {
    const script = new vm.Script(source(url, initial, workerId), {
      filename: url.href,
      importModuleDynamically(request, _parent, attributes) {
        return dynamic(request, url.href, attributes?.type);
      },
    });
    script.runInContext(scope);
  }
  return {
    start(module: boolean) {
      if (module) return evaluate(load(entry, true));
      return classic(entry, true);
    },
    importClassic(url: URL) {
      classic(url, false);
    },
  };
}
