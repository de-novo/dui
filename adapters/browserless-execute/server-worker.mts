#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { beforeEndlessTimers, renderNodeStyle, renderWebStyle } from "./server-handlers.mts";
import { AsyncLocalStorage } from "node:async_hooks";
import { pathToFileURL } from "node:url";
import { createRequire } from "node:module";
import { applicationStack } from "./application-stack.mjs";
import { wallClockNow } from "./host/wall-clock.mts";
import { monitorMemory } from "./memory-checkpoint.mts";
import { rules as memoryRules } from "./server-rules.mts";
import { confine, type Settings, type Resources, type Diagnostics } from "./server-io.mts";
import { bindRequest } from "./server-request.mts";
import { fixServerInputs } from "./server-inputs.mts";
import { stopServerTimers } from "./server-timers.mts";

function opt(name: string) {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
const root = path.resolve(opt("--root") ?? "");
const entry = path.resolve(opt("--entry") ?? "");
const requestUrlText = opt("--url") ?? "/";
const statePath = opt("--state-json");
const out = path.resolve(opt("--out") ?? "server-render.json");
const heapCapBytes = Number(opt("--heap-cap-bytes") ?? 0);
if (!root || !entry || !statePath) {
  console.error(
    "usage: server-worker.mts --root DIR --entry FILE --url PATH --state-json state.json --out render.json",
  );
  process.exit(2);
}
const tempRoot = path.dirname(out);
const [state, requestPlan, resources]: [Settings, Parameters<typeof bindRequest>[0], Resources] =
  JSON.parse(fs.readFileSync(statePath, "utf8"));
const started = wallClockNow();
const diagnostics: Diagnostics = {
  unresolvedInputs: [],
  blocked: [],
  filesystemDenied: [],
  network: { answered: [], failed: [], pending: [] },
  appliedInputs: [],
};
const { memoryCheckpoint, memoryEvidence } = monitorMemory(
  memoryRules,
  heapCapBytes,
  () => new Promise((resolve) => setImmediate(resolve)),
  writeMemoryCapFailure,
);
function writeMemoryCapFailure(
  entry: Parameters<Parameters<typeof monitorMemory>[3]>[0],
  message: string,
): never {
  const report = {
    status: 0,
    headers: {},
    html: "",
    diagnostics,
    error: {
      message,
      code: "memory-cap-exceeded",
      measuredBytes: entry.measuredBytes,
      capBytes: entry.capBytes,
      checkpoint: entry.checkpoint,
    },
    memory: memoryEvidence(),
    metrics: {
      wallMs: Math.round(wallClockNow() - started),
      rssBytes: process.memoryUsage().rss,
    },
  };
  writeReport(out, report);
  process.exit(0);
}
const { writeReport, serverAsset, importContractModule } = confine(
  state,
  resources,
  diagnostics,
  root,
  entry,
  tempRoot,
);
if (typeof Reflect.get(globalThis, "AsyncLocalStorage") !== "function")
  Reflect.set(globalThis, "AsyncLocalStorage", AsyncLocalStorage);
let runtimeRouteMatcher;
function unmatchedRoute() {
  return {
    status: 0,
    headers: {},
    html: "",
    diagnostics,
    metrics: { wallMs: Math.round(wallClockNow() - started) },
  };
}
function exportedValue(module: unknown, name: string | string[]) {
  if (!name || name === "default" || !name.length)
    return (module as { default?: unknown })?.default ?? module;
  let value = module;
  for (const part of typeof name === "string" ? name.split(".") : name)
    value = (value as Record<string, unknown>)?.[part];
  return value;
}
function matcherJson(value: unknown, depth = 0): unknown {
  if (
    value === null ||
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean"
  )
    return value;
  if (!value || typeof value !== "object" || depth > 16) return undefined;
  if (Array.isArray(value))
    return value.map((item) => matcherJson(item, depth + 1)).filter((item) => item !== undefined);
  const out: Record<string, unknown> = {};
  for (const [key, item] of Object.entries(value)) {
    const converted = matcherJson(item, depth + 1);
    if (converted !== undefined) out[key] = converted;
  }
  return out;
}
function matchersFromOfficialRoutes(manifest: unknown) {
  const routes = (manifest as { routes?: unknown })?.routes;
  if (!Array.isArray(routes)) return [];
  return routes
    .filter((route) => route?.pattern instanceof RegExp)
    .map((route) => ({
      page: String(route.id ?? ""),
      regex: route.pattern.source,
      flags: route.pattern.flags,
      params: matcherJson(route.params ?? null) ?? null,
    }));
}
function selectOfficialMatcher(
  matchers: ReturnType<typeof matchersFromOfficialRoutes>,
  pathname: string,
) {
  for (const matcher of matchers) {
    try {
      if (new RegExp(matcher.regex, matcher.flags ?? "").test(pathname)) return matcher;
    } catch {
      /* an inapplicable official matcher is simply not selected */
    }
  }
  return null;
}
async function loadServerEntryModule(file: string) {
  const require = createRequire(file);
  try {
    return require(file);
  } catch (error) {
    if (
      !["ERR_REQUIRE_ESM", "ERR_REQUIRE_ASYNC_MODULE"].includes(
        (error as NodeJS.ErrnoException)?.code ?? "",
      )
    )
      throw error;
    return import(pathToFileURL(file).href);
  }
}
let result:
  | {
      status: number;
      html: string;
      headers: unknown;
      diagnostics: unknown;
      metrics: unknown;
      error?: {
        message: string;
        code?: string;
        permission?: unknown;
        resource?: unknown;
        stack?: string[];
      };
      input?: unknown;
      memory?: unknown;
    }
  | undefined;
try {
  await memoryCheckpoint("worker-start");
  const requestedWorkingDirectory = path.resolve(String(state.workingDirectory || root));
  process.cwd = () => requestedWorkingDirectory;
  const contract = state.contract;
  if (!contract) {
    throw new Error("built server entry has no declared construction contract");
  }
  fixServerInputs((name) => {
    diagnostics.unseeded = [...new Set([...(diagnostics.unseeded ?? []), name])].sort();
  });
  const mod = await beforeEndlessTimers(loadServerEntryModule(entry));
  await memoryCheckpoint("entry-loaded");
  let manifest;
  if (contract.manifest) {
    try {
      const manifestModule = await importContractModule(contract.manifest.module);
      manifest = exportedValue(manifestModule, contract.manifest.export ?? "default");
      const matchers = matchersFromOfficialRoutes(manifest);
      const pathname = new URL(requestUrlText, "https://dui.local").pathname;
      runtimeRouteMatcher = selectOfficialMatcher(matchers, pathname) ?? undefined;
      if (!runtimeRouteMatcher) {
        diagnostics.unresolvedInputs.push({
          type: "route-matcher-missing",
          pathname,
          reason: "the official built route table has no matcher for the request URL",
        });
        result = unmatchedRoute();
      }
    } catch (error) {
      diagnostics.unresolvedInputs.push({
        type: "route-matcher-missing",
        reason: `official built route matcher module could not be executed: ${error instanceof Error ? error.message : String(error)}`,
      });
      result = unmatchedRoute();
    }
  }
  if (!result) {
    const exported = exportedValue(mod, contract.export);
    if (typeof exported !== "function")
      throw new Error("declared built server export is not constructable");
    const args = manifest === undefined ? [] : [manifest];
    let server;
    if (contract.construct === "direct") server = exported;
    else if (contract.construct === "factory") server = exported(...args);
    else if (contract.construct === "class") server = Reflect.construct(exported, args);
    else throw new Error("declared built server construction kind is unsupported");
    if (contract.initialize && typeof server?.init === "function") {
      await beforeEndlessTimers(
        server.init({
          env: state.env ?? {},
          read: contract.assetReader ? serverAsset : undefined,
        }),
      );
    }
    await memoryCheckpoint("server-constructed");
    if (contract.node) {
      const handler = typeof server === "function" ? server : server?.handler;
      if (typeof handler !== "function")
        throw new Error("declared built server object has no node request handler");
      const prepared = bindRequest(requestPlan, requestUrlText, runtimeRouteMatcher, diagnostics);
      result = prepared
        ? await renderNodeStyle(handler, prepared, diagnostics, started)
        : unmatchedRoute();
    } else {
      const invoke = String(contract.invoke);
      const owner = server && typeof server === "object" ? server : mod;
      const handler =
        typeof server === "function" && invoke === "respond" ? server : owner?.[invoke];
      if (typeof handler !== "function")
        throw new Error("declared built server object has no web request handler");
      const prepared = bindRequest(requestPlan, requestUrlText, runtimeRouteMatcher, diagnostics);
      result = prepared
        ? await beforeEndlessTimers(
            renderWebStyle(handler, owner, serverAsset, prepared, diagnostics, started),
          )
        : unmatchedRoute();
    }
    await memoryCheckpoint("render-complete");
  }
} catch (error) {
  const details = error as {
    stack?: unknown;
    code?: string;
    permission?: unknown;
    resource?: unknown;
  };
  result = {
    status: 0,
    headers: {},
    html: "",
    diagnostics,
    error: {
      message: error instanceof Error ? error.message : String(error),
      code: details?.code,
      permission: details?.permission,
      resource: details?.resource,
      stack:
        typeof details?.stack === "string"
          ? applicationStack(details.stack).split("\n").slice(0, 8)
          : undefined,
    },
    metrics: { wallMs: Math.round(wallClockNow() - started), rssBytes: process.memoryUsage().rss },
  };
}
stopServerTimers();
result.input = { root, entry, url: requestUrlText };
await memoryCheckpoint("before-serialization");
result.memory = memoryEvidence();
writeReport(out, result);
console.log(
  JSON.stringify({
    out,
    status: result.status,
    bytes: result.html?.length ?? 0,
    unresolved: diagnostics.unresolvedInputs.length,
    error: result.error?.message,
  }),
);
