// Install the Node hooks before evaluating the build. Only the native
// filesystem, module loader and Fetch objects live on this side of the plan.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import Module, { registerHooks } from "node:module";
import { trackHostWork } from "./server-host-work.mts";
import { putUnits, rules } from "./server-rules.mts";
interface Contract {
  export: string[];
  construct: "direct" | "factory" | "class" | null;
  initialize: boolean;
  assetReader: boolean;
  assetRoots: string[];
  manifest: { module?: unknown; export: string[] } | null;
  invoke: string;
  node: boolean;
}
interface Operations {
  read: string[];
  write: string[];
}
export interface Settings {
  contract: Contract | null;
  readRoots: string[] | null;
  workingDirectory: string | null;
  blocked: string[];
  filesystem: Operations & { promises: Operations };
  env: unknown;
}
export type Resources = Record<string, ["answered" | "pending" | "failed", unknown, string]>;
export interface Diagnostics {
  unresolvedInputs: unknown[];
  blocked: unknown[];
  filesystemDenied: unknown[];
  network: { answered: unknown[]; failed: unknown[]; pending: unknown[] };
  appliedInputs: unknown[];
  unseeded?: string[];
  unfinishedResponse?: boolean;
}

export function confine(
  state: Settings,
  resources: Resources,
  diagnostics: Diagnostics,
  root: string,
  entry: string,
  tempRoot: string,
) {
  const originalFs = {
    realpathSync: fs.realpathSync,
    existsSync: fs.existsSync,
    createReadStream: fs.createReadStream,
    writeFileSync: fs.writeFileSync,
    mkdirSync: fs.mkdirSync,
  };

  function realPath(file: string) {
    try {
      return originalFs.realpathSync(file);
    } catch {
      return file;
    }
  }
  function addRoot(folder: string, write: boolean) {
    putUnits(folder);
    rules.dui_server_root(folder.length, write);
  }
  for (const folder of state.readRoots ?? [root]) addRoot(realPath(path.resolve(folder)), false);
  addRoot(realPath(tempRoot), true);
  function canonical(file: unknown) {
    if (file instanceof URL) {
      try {
        file = fileURLToPath(file);
      } catch {
        return String(file);
      }
    }
    const text = Buffer.isBuffer(file) ? file.toString() : String(file ?? "");
    // An empty name would resolve to the working directory.
    return text && realPath(path.resolve(text));
  }
  const separator = path.sep.charCodeAt(0);
  function allowed(file: unknown, write: boolean) {
    const real = canonical(file);
    putUnits(real);
    return Boolean(rules.dui_server_allows(real.length, write, separator));
  }
  function denyFs(file: unknown, operation: string, access: string) {
    if (diagnostics.filesystemDenied.length < 64) {
      diagnostics.filesystemDenied.push({ operation, access, path: String(file) });
    }
    const error = new Error(
      `server-render filesystem ${access} is outside the confined roots: ${operation}`,
    );
    Object.assign(error, { code: "ERR_DUI_CONFINED_FS" });
    return error;
  }
  function pathArgument(args: unknown[]) {
    const first = args[0];
    return typeof first === "string" || Buffer.isBuffer(first) || first instanceof URL
      ? first
      : null;
  }
  // Node exposes overloaded functions. Forward the original receiver and
  // argument list unchanged after checking the path.
  function wrap(name: string, access: "read" | "write", promises: boolean) {
    const host = promises ? fs.promises : fs;
    const original = Reflect.get(host, name);
    if (typeof original !== "function") return;
    function call(receiver: unknown, args: unknown[]) {
      const file = pathArgument(args);
      if (file && !allowed(file, access === "write"))
        throw denyFs(file, promises ? "promises." + name : name, access);
      return Reflect.apply(original, receiver, args);
    }
    Reflect.set(
      host,
      name,
      promises
        ? async function confinedPromise(this: unknown, ...args: unknown[]) {
            return trackHostWork(call(this, args) as Promise<unknown>);
          }
        : function confinedSync(this: unknown, ...args: unknown[]) {
            return call(this, args);
          },
    );
  }
  for (const access of ["read", "write"] as const) {
    for (const name of state.filesystem[access]) wrap(name, access, false);
    for (const name of state.filesystem.promises[access]) wrap(name, access, true);
  }
  const originalOpenSync = fs.openSync;
  fs.openSync = function confinedOpen(file, flags, ...rest) {
    const text = String(flags);
    putUnits(text);
    const bits = typeof flags === "number" ? flags : 0;
    const write = Boolean(rules.dui_server_open_writes(text.length, bits));
    if (!allowed(file, write)) throw denyFs(file, "openSync", write ? "write" : "read");
    return originalOpenSync.call(this, file, flags, ...rest);
  };
  const originalExists = fs.existsSync;
  fs.existsSync = function confinedExists(file) {
    if (!allowed(file, false) && !allowed(file, true)) return false;
    return originalExists.call(this, file);
  };
  const loader = Module as typeof Module & {
    _load(request: string, parent: unknown, isMain: boolean): unknown;
  };
  const originalLoad = loader._load;
  const blockedModules = new Set(state.blocked);
  loader._load = function confinedModuleLoad(request, parent, isMain) {
    if (blockedModules.has(request)) throw blockedBuiltinError(request);
    return originalLoad.call(this, request, parent, isMain);
  };
  function blockedBuiltinError(request: string) {
    if (diagnostics.blocked.length < 64)
      diagnostics.blocked.push({ type: "builtin", name: request });
    const error = new Error(
      `server-render builtin is unavailable in the confined worker: ${request}`,
    );
    Object.assign(error, { code: "ERR_DUI_BLOCKED_BUILTIN" });
    return error;
  }
  registerHooks({
    resolve(specifier, context, nextResolve) {
      if (blockedModules.has(specifier)) throw blockedBuiltinError(specifier);
      return nextResolve(specifier, context);
    },
  });
  const originalGetBuiltinModule = process.getBuiltinModule?.bind(process);
  if (originalGetBuiltinModule) {
    process.getBuiltinModule = function confinedGetBuiltinModule(request: string) {
      if (blockedModules.has(String(request))) throw blockedBuiltinError(String(request));
      return originalGetBuiltinModule(request);
    };
  }
  if (typeof globalThis.WebSocket === "function") {
    const ConfinedWebSocket = class {
      constructor() {
        if (diagnostics.blocked.length < 64)
          diagnostics.blocked.push({ type: "network", name: "WebSocket" });
        const error = new Error(
          "server-render network access is unavailable in the confined worker: WebSocket",
        );
        Object.assign(error, { code: "ERR_DUI_BLOCKED_NETWORK" });
        throw error;
      }
    };
    Object.defineProperty(globalThis, "WebSocket", {
      configurable: false,
      enumerable: false,
      writable: false,
      value: ConfinedWebSocket,
    });
  }
  function resourceEntry(urlText: string, base: string) {
    let absolute;
    let pathname = null;
    try {
      absolute = new URL(urlText, base).href;
      pathname = new URL(absolute).pathname;
    } catch {
      absolute = String(urlText);
    }
    for (const key of [absolute, pathname, String(urlText)]) {
      if (key && Object.prototype.hasOwnProperty.call(resources, key)) return resources[key];
    }
    return undefined;
  }
  globalThis.fetch = async function confinedFetch(source, init = {}) {
    const input = source instanceof URL ? String(source) : source;
    const urlText = typeof input === "string" ? input : (input?.url ?? String(input));
    const exact = resourceEntry(urlText, "https://dui.local/");
    if (exact?.[0] === "answered") {
      diagnostics.network.answered.push({ url: urlText, source: "declared" });
      const body = typeof exact[1] === "string" ? exact[1] : JSON.stringify(exact[1]);
      return new Response(body, {
        status: 200,
        headers: { "content-type": exact[2] },
      });
    }
    if (exact?.[0] === "failed") {
      diagnostics.network.failed.push({ url: urlText, source: "declared" });
      throw new TypeError("fetch failed (declared resource failure)");
    }
    diagnostics.unresolvedInputs.push({
      type: "server-fetch",
      url: urlText,
      reason: "no declared server resource answer",
    });
    diagnostics.network.pending.push({
      url: urlText,
      init: {
        method: init?.method ?? (typeof input === "string" ? undefined : input?.method) ?? "GET",
      },
    });
    throw new TypeError("server-render fetch input is undeclared");
  };
  function serverAsset(file: unknown) {
    const name = String(file ?? "");
    putUnits(name);
    const start = rules.dui_server_asset(name.length);
    if (start < 0) return null;
    const clean = name.slice(start);
    const candidates = (state.contract?.assetRoots ?? []).map((base) =>
      path.join(root, base, clean),
    );
    candidates.push(path.join(path.dirname(entry), clean));
    for (const candidate of candidates) {
      if (allowed(candidate, false) && originalFs.existsSync(candidate))
        return originalFs.createReadStream(candidate);
    }
    return null;
  }
  function contractPath(file: unknown) {
    const base = path.resolve(state.workingDirectory ?? root);
    return path.resolve(base, String(file ?? ""));
  }
  async function importContractModule(file: unknown) {
    const resolved = contractPath(file);
    if (!resolved || !originalFs.existsSync(resolved) || !allowed(resolved, false)) {
      throw new Error(
        `declared server module is unavailable inside the confined read roots: ${file}`,
      );
    }
    return import(pathToFileURL(resolved).href);
  }

  function writeReport(out: string, report: unknown) {
    originalFs.mkdirSync(path.dirname(out), { recursive: true });
    originalFs.writeFileSync(out, JSON.stringify(report) + "\n");
  }
  return { writeReport, serverAsset, importContractModule };
}
