// Node owns the live VM graph, the document's script elements and the task queue.
// The Rust DOM decides admission. Its existing Blob registry checks lifetime,
// byte budgets and script MIME before this host can create a VM module.
import vm from "node:vm";
import { moduleLoadError } from "../browserless-execute/host/artifacts.mjs";
import { context, window } from "../browserless-execute/host/sandbox.mjs";
import { readBlobScript } from "../browserless-execute/network/blob-urls.mts";
import { network } from "../browserless-execute/network/ledger.mts";
import {
  isModuleScript,
  runInsertedModule,
} from "../browserless-execute/scripts/document-modules.mts";
import { runInsertedScript } from "../browserless-execute/scripts/inserted-scripts.mts";
import {
  finishDynamicModule,
  instantiateModule,
  moduleCache,
  registerModule,
  requestKey,
} from "../browserless-execute/scripts/module-graph.mjs";
import {
  executableClassicScript,
  moduleType,
  type ModuleType,
} from "../browserless-execute/scripts/module-types.mts";
import { current } from "./engine/current.mts";

function refusal(kind: "integrity" | "module" | "import", value: string | boolean) {
  return current().call("blob_script_refusal", [], kind, value) as string | null;
}

function insert(
  script: HTMLScriptElement,
  executed: WeakSet<HTMLScriptElement>,
  run: (script: HTMLScriptElement, source: string, filename: string) => void,
) {
  if (executed.has(script)) return;
  const address = new URL(script.src);
  const reason = refusal("integrity", script.hasAttribute("integrity"));
  if (reason) {
    network.pending.push({ type: "script", url: "blob:", reason });
    return;
  }
  if (isModuleScript(script)) {
    executed.add(script);
    // Acquire before yielding. The element or URL may change before dispatch.
    let mod: vm.Module;
    try {
      mod = instantiateModule(address.href);
    } catch {
      runInsertedScript(script, () => "failed");
      return;
    }
    runInsertedScript(script, () => runInsertedModule(script, mod));
    return;
  }
  if (!executableClassicScript(script)) return;
  executed.add(script);
  const answer = readBlobScript(window, address, { type: "script", url: address.href }, true);
  runInsertedScript(script, () => {
    if (answer?.source === undefined) return answer?.unavailable ? "unknown" : "failed";
    run(script, answer.source, address.href);
    return "ran";
  });
}

function dynamic(name: string, from: string, attributes?: NodeJS.Dict<string>) {
  return finishDynamicModule(instantiateModule(name, from, "dependency", moduleType(attributes)));
}

function checkImport(specifier: string) {
  const reason = refusal("import", URL.parse(specifier)?.protocol ?? "");
  if (reason) throw moduleLoadError(reason);
}

function blobModule(address: string, type: ModuleType) {
  const reason = refusal("module", type);
  if (reason) throw moduleLoadError(reason);
  const cached = moduleCache.get(address);
  if (cached) return cached.mod;
  const answer = readBlobScript(window, new URL(address), { type: "module", url: address }, false);
  if (answer?.source === undefined)
    throw moduleLoadError(answer?.reason ?? "blob module unavailable");
  const mod = new vm.SourceTextModule(answer.source, {
    context,
    identifier: address,
    initializeImportMeta(meta) {
      meta.url = address;
    },
    importModuleDynamically: (name, _, attributes) => dynamic(name, address, attributes),
  });
  // Register before visiting static imports so a cycle finds the same object.
  const record = registerModule(address, mod);
  try {
    for (const { specifier, attributes } of mod.moduleRequests) {
      record.dependencies.set(
        requestKey(specifier, attributes),
        instantiateModule(specifier, address, "dependency", moduleType(attributes)),
      );
    }
  } catch (error) {
    moduleCache.delete(address);
    throw error;
  }
  return mod;
}
export const documentBlobScripts = { insert, checkImport, module: blobModule, dynamic };
