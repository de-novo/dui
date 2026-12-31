// Loading the sources of a face from declared, local or recorded bytes.
import parseDataUrl from "data-urls";
import { remoteBodyBytes } from "../remote-rules.mjs";
import { readArtifact, state } from "../host/artifacts.mjs";
import { sha256Hex } from "../host/digest.mjs";
import { network } from "../network/ledger.mts";
import { pendingRemoteRequest, requestFails } from "../host/page-objects.mts";
import { documentBaseUrl, executedOrigin, resolveLocal } from "../network/served-resources.mts";
import { rules, putUnits, fontActions as action } from "../worker-rules.mts";
import type { Source } from "./font-descriptors.mts";
import type { Face, Attempt, Loaded } from "./font-face-state.mts";
import type { NetworkFact } from "../network/ledger.mts";
import type { RemoteEntry } from "../remote-rules.mjs";
type RemoteFont = RemoteEntry & {
  requestOrigin?: string;
  accessControlAllowOrigin?: string;
  reason?: string;
};
type Common = { kind: "url"; url: string; resolvedUrl: string; formatHint?: string };
type Result = Attempt | (Loaded & { outcome: "loaded" });
import { parseFontData } from "./font-binary.mts";

export function copyBufferSource(source: unknown) {
  if (ArrayBuffer.isView(source)) {
    return Buffer.from(new Uint8Array(source.buffer, source.byteOffset, source.byteLength));
  }
  if (
    source instanceof ArrayBuffer ||
    Object.prototype.toString.call(source) === "[object ArrayBuffer]"
  ) {
    return Buffer.from(new Uint8Array(source as ArrayBuffer));
  }
  return null;
}

function noteFontNetwork(
  status: "answered" | "failed",
  url: string,
  extra: Partial<NetworkFact> = {},
) {
  const key = `${status}\0${url}\0${extra.source ?? ""}\0${extra.sha256 ?? ""}`;
  putUnits(key);
  if (!rules.dui_font_first_observation()) return;
  network[status].push({ url, type: "font", ...extra });
}
function fontRequestFact() {
  return {
    method: "GET",
    mode: "cors",
    credentials: "same-origin",
    hasAuthorHeaders: false,
    hasBody: false,
    explicitCredentials: false,
  };
}
function fontRemoteResourceEntry(href: string) {
  const resources =
    (state.environment as { remoteFontResources?: Record<string, RemoteFont> } | undefined)
      ?.remoteFontResources ?? {};
  return Object.hasOwn(resources, href) ? resources[href] : undefined;
}
// Decode only the source selected by the Rust rule. Keep body bytes out of
// the network ledger and out of failed attempts.
function inspect(
  common: Common,
  sourceKind: string,
  bytes: Uint8Array,
  meta: { file?: string; finalUrl?: string; contentType?: string } = {},
): Result {
  const parsed = parseFontData(bytes, common.formatHint);
  const sha256 = sha256Hex(bytes);
  const response = {
    bytes: bytes.length,
    sha256,
    ...(meta.file ? { file: meta.file } : {}),
    ...(meta.finalUrl !== undefined ? { finalUrl: meta.finalUrl } : {}),
  };
  const fact = { source: sourceKind, ...response };
  if (!parsed.ok) {
    if (sourceKind !== "data-url")
      noteFontNetwork("failed", common.resolvedUrl, { ...fact, reason: parsed.reason });
    return { ...common, outcome: "failure", ...response, reason: parsed.reason };
  }
  noteFontNetwork("answered", common.resolvedUrl, fact);
  return {
    ...common,
    outcome: "loaded",
    sourceKind,
    bytes,
    ...meta,
    format: parsed.format,
    ...(sourceKind === "remote-resource" ? { sha256 } : {}),
  };
}

function artifact(common: Common): Result {
  const file = resolveLocal(common.resolvedUrl, false, "font");
  if (!file)
    return {
      ...common,
      outcome: "failure",
      reason: "the same-origin font file is unavailable in the confined artifact",
    };
  let bytes: Uint8Array;
  try {
    bytes = readArtifact(file);
  } catch (error) {
    return {
      ...common,
      outcome: "failure",
      file,
      reason: `the same-origin font file could not be read: ${error instanceof Error ? error.message : String(error)}`,
    };
  }
  return inspect(common, "local-file", bytes, { file });
}

function recorded(common: Common): Result {
  const absolute = common.resolvedUrl;
  const refuse = (reason: string, ledger = reason): Attempt => {
    noteFontNetwork("failed", absolute, { source: "remote-resource", reason: ledger });
    return { ...common, outcome: "failure", reason };
  };
  const entry = fontRemoteResourceEntry(absolute);
  if (!entry) {
    const reason = "no recorded remote response";
    pendingRemoteRequest("font", absolute, fontRequestFact(), reason);
    return { ...common, outcome: "pending", reason };
  }
  const decision = rules.dui_font_remote(
    entry.status === "fetched",
    entry.requestOrigin === "https://dui.local",
    entry.accessControlAllowOrigin === "*",
  );
  if (decision === action.UNAVAILABLE)
    return refuse(
      `remote font is unavailable: ${entry.reason ?? "no reason recorded"}`,
      entry.reason ?? "remote font is unavailable",
    );
  if (decision === action.ORIGIN)
    return refuse("the recorded response was not fetched in CORS font mode");
  if (decision === action.CORS)
    return refuse(
      "the remote font response lacks origin-independent Access-Control-Allow-Origin: *",
    );
  const bytes = remoteBodyBytes(entry);
  if (!bytes || sha256Hex(bytes) !== entry.sha256)
    return refuse("the recorded remote font bytes are missing or contradict their content hash");
  const result = inspect(common, "remote-resource", bytes, {
    ...(typeof entry.finalUrl === "string" ? { finalUrl: entry.finalUrl } : {}),
    ...(typeof entry.contentType === "string" ? { contentType: entry.contentType } : {}),
  });
  if (result.outcome === "loaded") result.finalUrl ??= absolute;
  return result;
}

function attemptFontSource(source: Source): Result {
  const supported =
    source.kind === "url" &&
    !source.tech?.some((value) => {
      putUnits(value);
      return !rules.dui_font_tech();
    });
  let parsed: URL | undefined;
  if (source.kind === "url" && supported) {
    try {
      parsed = new URL(source.url, documentBaseUrl());
      parsed.hash = "";
    } catch {
      /* Leave malformed URLs unresolved for the selection rule. */
    }
  }
  const route = rules.dui_font_route(
    source.kind === "local",
    supported,
    !!parsed,
    parsed?.protocol === "data:",
    !!parsed && parsed.origin === executedOrigin(),
    parsed?.protocol === "file:",
  );
  if (source.kind === "local")
    return {
      ...source,
      outcome: "unavailable",
      reason: "the deterministic executor has no installed local font catalog",
    };
  const url = source.url;
  if (route === action.UNSUPPORTED)
    return {
      kind: "url",
      url,
      outcome: "unsupported",
      reason: "the font source requires unsupported font technology",
    };
  if (!parsed)
    return { kind: "url", url, outcome: "failure", reason: "the font source URL is invalid" };
  const common: Common = {
    kind: "url",
    url,
    resolvedUrl: parsed.href,
    ...(source.format ? { formatHint: source.format } : {}),
  };
  if (parsed.protocol !== "data:" && requestFails("font", parsed.href))
    return { ...common, outcome: "failure", reason: "declared-failure" };
  if (route === action.ARTIFACT) return artifact(common);
  if (route === action.RECORDED) return recorded(common);
  const data = parseDataUrl(parsed.href);
  if (!data) return { ...common, outcome: "failure", reason: "the font data URL is invalid" };
  return inspect(common, "data-url", data.body, { contentType: data.mimeType.toString() });
}
export function chooseFontSource(internal: Face): Result | { outcome: "failure"; reason: string } {
  internal.loadEvidence.attempts = [];
  for (const source of internal.sources ?? []) {
    const outcome = attemptFontSource(source);
    if (outcome.outcome !== "loaded") internal.loadEvidence.attempts.push(outcome);
    if (rules.dui_font_stop(outcome.outcome === "loaded", outcome.outcome === "pending"))
      return outcome;
  }
  const last = internal.loadEvidence.attempts.at(-1);
  return {
    outcome: "failure",
    reason: last?.reason ?? "the font source list contains no usable source",
  };
}
