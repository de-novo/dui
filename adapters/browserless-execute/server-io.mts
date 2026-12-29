// Install the Node hooks before evaluating the build. Only the native
// filesystem, module loader and Fetch objects live on this side of the plan.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import Module, { registerHooks } from "node:module";
import { trackHostWork } from "./server-host-work.mts";
interface Contract {
  export: string[];
  construct: "direct" | "factory" | "class" | null;
  initialize: boolean;
  assetReader: boolean;
  assetRoots: unknown[];
  manifest: { module?: unknown; export?: string } | null;
  invoke: unknown;
  node: boolean;
}
export interface Settings {
  contract: Contract | null;
  readRoots: unknown[] | null;
  workingDirectory: unknown;
  blocked: string[];
  env: unknown;
}
export type Resources = Record<string, ["answered" | "pending" | "failed", unknown, string | null]>;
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

  const readRoots = (state.readRoots ?? [root])
    .map((value) => path.resolve(String(value)))
    .map((value) => {
      try {
        return originalFs.realpathSync(value);
      } catch {
        return value;
      }
    });
  const tempReal = (() => {
    try {
      return originalFs.realpathSync(tempRoot);
    } catch {
      return tempRoot;
    }
  })();
  function canonical(file: unknown) {
    if (file instanceof URL) {
      try {
        file = fileURLToPath(file);
      } catch {
        return String(file);
      }
    }
    const text = Buffer.isBuffer(file) ? file.toString() : String(file ?? "");
    if (!text || text.includes("\0")) return "";
    const resolved = path.resolve(text);
    try {
      return originalFs.realpathSync(resolved);
    } catch {
      return resolved;
    }
  }
  function inside(file: string, base: string) {
    return file === base || file.startsWith(base + path.sep);
  }
  function readAllowed(file: unknown) {
    const real = canonical(file);
    return Boolean(real) && readRoots.some((base) => inside(real, base));
  }
  function writeAllowed(file: unknown) {
    const real = canonical(file);
    return Boolean(real) && inside(real, tempReal);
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
  function wrap(name: string, access: string, promises = false) {
    const host = promises ? fs.promises : fs;
    const original = Reflect.get(host, name);
    if (typeof original !== "function") return;
    function call(receiver: unknown, args: unknown[]) {
      const file = pathArgument(args);
      if (file && !(access === "read" ? readAllowed(file) : writeAllowed(file)))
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
  for (const name of [
    "readFileSync",
    "readdirSync",
    "statSync",
    "lstatSync",
    "realpathSync",
    "createReadStream",
    "accessSync",
    "opendirSync",
  ])
    wrap(name, "read");
  for (const name of [
    "writeFileSync",
    "appendFileSync",
    "mkdirSync",
    "rmSync",
    "renameSync",
    "copyFileSync",
    "cpSync",
    "unlinkSync",
    "symlinkSync",
    "linkSync",
    "chmodSync",
    "chownSync",
    "utimesSync",
    "truncateSync",
    "createWriteStream",
  ])
    wrap(name, "write");
  const originalOpenSync = fs.openSync;
  fs.openSync = function confinedOpen(file, flags, ...rest) {
    const write =
      /[wax+]/.test(String(flags)) || (typeof flags === "number" && (flags & 1 || flags & 2));
    if (write ? !writeAllowed(file) : !readAllowed(file))
      throw denyFs(file, "openSync", write ? "write" : "read");
    return originalOpenSync.call(this, file, flags, ...rest);
  };
  const originalExists = fs.existsSync;
  fs.existsSync = function confinedExists(file) {
    if (!readAllowed(file) && !writeAllowed(file)) return false;
    return originalExists.call(this, file);
  };
  if (fs.promises) {
    for (const [name, access] of Object.entries({
      readFile: "read",
      readdir: "read",
      stat: "read",
      lstat: "read",
      realpath: "read",
      access: "read",
      open: "read",
      writeFile: "write",
      appendFile: "write",
      mkdir: "write",
      rm: "write",
      rename: "write",
      copyFile: "write",
      cp: "write",
      unlink: "write",
      symlink: "write",
      link: "write",
      chmod: "write",
      chown: "write",
      utimes: "write",
      truncate: "write",
    })) {
      wrap(name, access, true);
    }
  }
  const loader = Module as typeof Module & {
    _load(request: string, parent: unknown, isMain: boolean): unknown;
  };
  const originalLoad = loader._load;
  const blockedModules = new Set(state.blocked.flatMap((name) => [name, "node:" + name]));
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
      const name = specifier.startsWith("node:") ? specifier : `node:${specifier}`;
      if (blockedModules.has(specifier) || blockedModules.has(name))
        throw blockedBuiltinError(specifier);
      return nextResolve(specifier, context);
    },
  });
  const originalGetBuiltinModule = process.getBuiltinModule?.bind(process);
  if (originalGetBuiltinModule) {
    process.getBuiltinModule = function confinedGetBuiltinModule(request: string) {
      const name = String(request).startsWith("node:") ? String(request) : `node:${request}`;
      if (blockedModules.has(String(request)) || blockedModules.has(name))
        throw blockedBuiltinError(String(request));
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
        headers: { "content-type": exact[2] ?? "application/json" },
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
    const clean = String(file ?? "").replace(/^\/+/, "");
    if (!clean || clean.includes("\0") || clean.split("/").includes("..")) return null;
    const entryDir = path.dirname(entry);
    const declaredRoots = state.contract?.assetRoots ?? [];
    const candidates = [];
    for (const base of declaredRoots) {
      const cleanBase = String(base ?? "").replace(/^\/+|\/+$/g, "");
      candidates.push(path.join(root, cleanBase, clean));
    }
    candidates.push(path.join(entryDir, clean));
    for (const candidate of candidates) {
      if (readAllowed(candidate) && originalFs.existsSync(candidate))
        return originalFs.createReadStream(candidate);
    }
    return null;
  }
  function contractPath(file: unknown) {
    const base = path.resolve(String(state.workingDirectory || root));
    return path.resolve(base, String(file ?? ""));
  }
  async function importContractModule(file: unknown) {
    const resolved = contractPath(file);
    if (!resolved || !originalFs.existsSync(resolved) || !readAllowed(resolved)) {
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
