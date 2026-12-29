import { rules, networkRules, putUnits, resourceResult } from "../worker-rules.mts";
import type { RequestFacts } from "./request-facts.mts";
// Which declared, local or recorded resource answers a URL. This also runs while the
// document is still being constructed, so it owns the late binding to its window.
import { existsSync, realpathSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
// @ts-expect-error jsdom does not declare its Web IDL registry.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { mimeEssence } from "../remote-rules.mjs";
import {
  assetPrefix,
  insideRoot,
  mountedAsset,
  remoteResources,
  servedContentType,
  state,
} from "../host/artifacts.mjs";
import { baseUrl, root } from "../host/options.mts";
import { fetchServed, servedFile, servedOrigin } from "./served-origin.mts";

// jsdom can ask for a subresource while the JSDOM constructor is still returning, before
// this module's `window` binding is initialized. Resource resolution therefore uses this
// earlier var binding, assigned right after construction, and falls back to the input base URL.
var windowForResources: Window;
export function bindWindowForResources(created: Window) {
  windowForResources = created;
}

// The HTML parser's document mode for a document, or null when jsdom does not expose it.
export function documentParsingMode(document: Document) {
  try {
    const mode = idlUtils.implForWrapper(document)?._mode;
    return mode === "quirks" || mode === "limited-quirks" || mode === "no-quirks" ? mode : null;
  } catch {
    return null;
  }
}
// jsdom only fetches on behalf of a `link` (an external stylesheet) or a `style` (its
// imports) when it fetches a stylesheet.
export function stylesheetFetchOwner(element: Element) {
  putUnits(element?.localName ?? "");
  return Boolean(rules.dui_resource_sheet_owner());
}
// HTML "process the linked resource" for a stylesheet: a response whose Content-Type is
// not text/css is refused, unless the document is in quirks mode and the response is
// same-origin (every file this loader serves is). A refused sheet contributes no rules and
// its link fires `error`.
export function stylesheetResponseDecision(file: string, href: string, document: Document) {
  const type = servedContentType(file);
  const css = mimeEssence(type) === "text/css";
  const mode = type === null || css ? null : documentParsingMode(document);
  putUnits([mode, type, path.basename(file), href].join("\0"));
  const value = resourceResult(rules.dui_resource_sheet(type !== null, css));
  const split = value.indexOf("\0");
  const reason = value.slice(split + 1);
  return {
    outcome: value.slice(0, split),
    ...(type !== null ? { contentType: type } : {}),
    ...(reason ? { reason } : {}),
  };
}
// The remote stylesheet input for a URL (fragment removed), or undefined.
export function remoteResourceEntry(urlText: string) {
  let href;
  try {
    const url = new URL(urlText, baseUrl);
    if (!rules.dui_resource_recording(url.protocol === "blob:")) return undefined;
    url.hash = "";
    href = url.href;
  } catch {
    return undefined;
  }
  return Object.prototype.hasOwnProperty.call(remoteResources, href)
    ? remoteResources[href]
    : undefined;
}

export function documentBaseUrl() {
  return windowForResources?.document?.baseURI || baseUrl;
}
export function absoluteRequestUrl(urlText: string) {
  try {
    const url = new URL(String(urlText), documentBaseUrl());
    url.hash = "";
    return url.href;
  } catch {
    return null;
  }
}
export function executedOrigin() {
  try {
    return new URL(windowForResources.location?.href ?? baseUrl).origin;
  } catch {
    return new URL(baseUrl).origin;
  }
}
export function crossOriginUrl(urlText: string) {
  try {
    return new URL(urlText).origin !== executedOrigin();
  } catch {
    return false;
  }
}

/** The file an element of the page fetches: a running server is asked again for it. */
export function fetchLocal(urlText: string, exactRoot: boolean, destination: string) {
  return resolveLocal(urlText, exactRoot, destination, fetchServed);
}
export function resolveLocal(
  urlText: string,
  exactRoot = false,
  destination?: string,
  served = servedFile,
) {
  let url;
  try {
    url = new URL(urlText, documentBaseUrl());
  } catch {
    return null;
  }
  const source =
    networkRules.local[
      rules.dui_local_source(
        url.protocol === "blob:",
        !!assetPrefix,
        url.protocol === "file:",
        url.origin === new URL(baseUrl).origin,
        !!servedOrigin,
        exactRoot,
      )
    ];
  if (source === "missing") return null;
  if (source === "mounted") return mountedAsset(url);
  if (source === "file") {
    try {
      const direct = fileURLToPath(url);
      if (insideRoot(direct) && existsSync(direct)) return realpathSync(direct);
    } catch {
      return null;
    }
    return null;
  }
  if (source === "served") {
    url.hash = "";
    return served(url.href, destination ?? "empty")?.file ?? null;
  }
  putUnits(url.pathname);
  const length = rules.dui_resource_relative();
  if (length < 0) return null;
  const relative = resourceResult(length);
  const candidates = [path.join(root, relative)];
  if (source === "dist") candidates.push(path.join(root, "dist", relative));
  for (const candidate of candidates) {
    const normalized = path.normalize(candidate);
    if (!insideRoot(normalized)) continue;
    if (existsSync(normalized) && !normalized.endsWith(path.sep)) return realpathSync(normalized);
  }
  return null;
}

function resourceRequestMatches(entry: unknown, fact: RequestFacts | null) {
  const request =
    entry && typeof entry === "object" && !Array.isArray(entry) && "request" in entry
      ? entry.request
      : null;
  const valid = !!fact && typeof request === "object" && request !== null;
  const spec = (valid ? request : {}) as {
    method?: unknown;
    graphql?: { query?: unknown; operationName?: unknown };
  };
  const expected = spec.graphql;
  const actual = fact?.graphql;
  return rules.dui_declared_match(
    request != null,
    valid,
    typeof spec.method !== "string" ||
      spec.method.toUpperCase() === String(fact?.method ?? "GET").toUpperCase(),
    Object.hasOwn(spec, "graphql"),
    typeof expected?.query === "string" && actual?.query === expected.query,
    (actual?.operationName ?? null) === (expected?.operationName ?? null),
  );
}
function selectResourceEntry(candidate: unknown, fact: RequestFacts | null) {
  const matches = (Array.isArray(candidate) ? candidate : [candidate]).filter((entry) =>
    resourceRequestMatches(entry, fact),
  );
  return matches.length === 1 ? matches[0] : undefined;
}
export function resourceEntry(urlText: string, fact: RequestFacts | null = null) {
  const resources = state.environment?.resources ?? state.resources ?? {};
  let parsed;
  try {
    parsed = new URL(urlText, baseUrl);
  } catch {
    /* Raw spelling remains a possible key. */
  }
  const sameOrigin = !!parsed && parsed.origin === executedOrigin();
  const order = resourceResult(
    rules.dui_resource_keys(!!parsed, parsed?.protocol === "blob:", !!parsed?.search, sameOrigin),
  );
  const spellings: Record<string, string | undefined> = {
    h: parsed?.href,
    p: parsed?.pathname,
    pq: parsed && parsed.pathname + parsed.search,
    r: String(urlText),
  };
  for (const name of order.split(" ")) {
    const key = spellings[name];
    if (!key || !Object.prototype.hasOwnProperty.call(resources, key)) continue;
    const selected = selectResourceEntry(resources[key], fact);
    if (selected !== undefined) return selected;
  }
  return undefined;
}
