import { rules, networkRules, resourceResult, putUnits } from "../worker-rules.mts";
import type { RequestFacts, Input } from "./request-facts.mts";
// The controlled fetch.
import { statSync } from "node:fs";
import parseDataUrl from "data-urls";
import { corsDecision } from "../remote-rules.mjs";
import { state } from "../host/artifacts.mjs";
import { observingReplay } from "./replay-requests.mts";
import { servedMode } from "../host/options.mts";
import { publicFile } from "./public-files.mts";
import { define, window } from "../host/sandbox.mjs";
import { isWrittenAnswer } from "./declared-answer.mts";
import { network } from "./ledger.mts";
import {
  credentialedRequest,
  fetchRequestFacts,
  graphqlEvidenceFor,
  incompatibleRequestReason,
  ineligibleRemoteRequestReason,
  pendingRemoteRequest,
} from "./request-facts.mts";
import {
  answerDeclaredResource,
  declaredResponse,
  opaqueResponse,
  remoteScriptResponse,
  responseFor,
  withResponseUrl,
} from "./responses.mts";
import {
  absoluteRequestUrl,
  crossOriginUrl,
  executedOrigin,
  remoteResourceEntry,
  resolveLocal,
} from "./served-resources.mts";
import { updateAnswer } from "./update-requests.mts";
import { recordStateFailure, requestsFail } from "./request-mode.mts";
import { scheduledAnswer } from "./scheduled-connections.mts";
import { waitForAnswer } from "./waiting-request.mts";

const { TypeError: PageTypeError } = window;
// A page may show the message of a network error. This is the text of the reference browser; the
// reason is in the record.
const networkError = () => new PageTypeError("Failed to fetch");
const requestSignal = (input: Input, init?: RequestInit) =>
  (init?.signal === undefined ? input?.signal : init.signal) ?? undefined;

// A static build serves same-origin files. withCredentials does not change
// that request. Never use a directory, or count a failed read as an answer. A running server
// is never asked: the page's own request has no destination that says what it loads, and the
// server may pass it on to a real backend. A file that the project ships as it is needs no server.
export function localRequestFile(absolute: string, fact: RequestFacts) {
  if (incompatibleRequestReason(fact)) return null;
  if (servedMode) return publicFile(absolute);
  try {
    const file = resolveLocal(absolute);
    return file && statSync(file).isFile() ? file : null;
  } catch {
    return null;
  }
}

// These bytes travel in the request itself. Keep them inside the worker,
// including on failure, and never enqueue a payload as a remote candidate.

function inlineFetch(
  absolute: string,
  input: Input,
  init: RequestInit | undefined,
  facts: RequestFacts,
) {
  const record = { url: "data:", type: "fetch", source: "inline" };
  const fail = (reason: string) => {
    network.failed.push({ ...record, reason });
    throw networkError();
  };
  const pending = (reason: string) => {
    const entry = { ...record, reason };
    network.pending.push(entry);
    return waitForAnswer(entry, requestSignal(input, init));
  };
  const outcome = rules.dui_inline_request(
    facts.method === "GET",
    facts.hasBody,
    facts.method === "GET" && !facts.hasBody && !!(init?.integrity ?? input?.integrity),
    Buffer.byteLength(absolute),
  );
  const resources = state.environment?.resources ?? state.resources ?? {};
  const exact = !outcome && Object.hasOwn(resources, absolute) ? resources[absolute] : undefined;
  const action = resourceResult(
    rules.dui_resource_inline(
      outcome,
      exact === "failed",
      exact === "unknown",
      isWrittenAnswer(exact),
    ),
  );
  if (action === "declared" && isWrittenAnswer(exact)) {
    const response = declaredResponse(exact, absolute);
    network.answered.push({ ...record, source: "declared", provenance: "mock" });
    return response;
  }
  if (action !== "inline") return exact === "failed" ? fail(action) : pending(action);
  const data = parseDataUrl(absolute);
  if (!data) return fail(resourceResult(rules.dui_resource_decoded(false)));
  const response = new globalThis.Response(data.body, {
    statusText: "OK",
    headers: { "content-type": data.mimeType.toString() },
  });
  network.answered.push({ ...record, bytes: data.body.byteLength });
  return withResponseUrl(response, absolute, "basic");
}
function answerFetch(
  absolute: string,
  fact: RequestFacts,
  input: Input,
  init: RequestInit | undefined,
  redirects = 0,
): Response | Promise<Response> {
  // Only a URL record acquired by the File API binding can read a blob.
  putUnits(absolute.slice(0, 5));
  const scheme = resourceResult(rules.dui_resource_scheme());
  if (scheme === "blob") {
    network.failed.push({
      url: "blob:",
      type: "fetch",
      source: "blob",
      reason: "blob URL unavailable",
    });
    throw networkError();
  }
  if (scheme === "inline") return inlineFetch(absolute, input, init, fact);
  const declared = answerDeclaredResource(absolute, fact);
  const response = "response" in declared ? declared.response : undefined;
  const route = resourceResult(
    rules.dui_resource_fetch(!!response, !!declared.failed, !!declared.waits, !!declared.unknown),
  );
  if (route === "schedule" && response) {
    return scheduledAnswer(absolute, requestSignal(input, init), () => {
      network.answered.push({
        url: absolute,
        type: "fetch",
        source: "declared",
        provenance: declared.provenance,
        ...(observingReplay ? { status: response.status } : {}),
      });
      return response;
    });
  }
  if (route === "failed") {
    network.failed.push({ url: absolute, type: "fetch", source: declared.failed });
    throw networkError();
  }
  const waiting = (reason: string) =>
    waitForAnswer(
      pendingRemoteRequest("fetch", absolute, fact, reason),
      requestSignal(input, init),
    );
  if (route !== "update" && route !== "local") return waiting(route);
  const update =
    route === "local"
      ? null
      : updateAnswer(absolute, fact, init?.headers ?? input?.headers, redirects);
  if (update) {
    return update.then(async (response) => {
      network.answered.push({
        url: absolute,
        type: "fetch",
        source: "local-server",
        status: response.status,
      });
      if ("location" in response) {
        const next = response.location;
        // The request is still the same bodyless GET. Only the address can change its query.
        const facts = { ...fact };
        delete facts.graphql;
        delete facts.graphqlBody;
        Object.assign(facts, graphqlEvidenceFor(fact.method, next));
        const request = { headers: response.headers, signal: requestSignal(input, init) };
        const result = await answerFetch(next, facts, request, undefined, redirects + 1);
        Object.defineProperty(result, "redirected", { value: true });
        return result;
      }
      return withResponseUrl(response, response.url, "basic");
    });
  }
  const local = localRequestFile(absolute, fact);
  if (local) {
    const response = responseFor(local, absolute);
    network.answered.push({ url: absolute, type: "fetch", source: "local-file", file: local });
    return response;
  }
  const unanswered = (reason: string) => {
    if (!requestsFail) return waiting(reason);
    recordStateFailure("fetch", absolute, fact, reason);
    throw networkError();
  };
  const ineligible = ineligibleRemoteRequestReason(fact, absolute);
  const fallback =
    networkRules.fallback[
      rules.dui_fetch_fallback(
        !!ineligible,
        requestsFail,
        fact.mode === "same-origin",
        crossOriginUrl(absolute),
        servedMode,
      )
    ];
  if (fallback === "wait") return waiting(ineligible ?? "no recorded remote response");
  if (fallback === "fail") return unanswered(ineligible!);
  if (fallback === "reject") {
    const reason = `fetch ${absolute} is cross-origin while its request mode is same-origin; a browser rejects it with a network error`;
    network.failed.push({ url: absolute, type: "fetch", source: "remote-resource", reason });
    throw networkError();
  }
  const remote = remoteResourceEntry(absolute);
  if (remote) {
    const decision = corsDecision(remote, absolute, {
      initiator: "fetch",
      mode: fact.mode,
      credentialsMode: fact.credentials,
      origin: executedOrigin(),
    });
    putUnits(decision.outcome);
    const action = resourceResult(rules.dui_resource_remote(requestsFail));
    if (action === "accepted") {
      network.answered.push({
        url: absolute,
        type: "fetch",
        source: "remote-resource",
        sha256: remote.sha256,
        finalUrl: remote.finalUrl,
      });
      return remoteScriptResponse(remote, absolute);
    }
    if (action === "opaque") {
      network.answered.push({
        url: absolute,
        type: "fetch",
        source: "remote-resource",
        sha256: remote.sha256,
        opaque: true,
      });
      return opaqueResponse();
    }
    if (action === "refused") {
      network.failed.push({
        url: absolute,
        type: "fetch",
        source: "remote-resource",
        reason: decision.reason,
        sha256: remote.sha256,
        finalUrl: remote.finalUrl,
      });
      throw networkError();
    }
    return action === "state" ? unanswered(decision.reason!) : waiting(decision.reason!);
  }
  // Only built pages can replay a public response for a script request.
  putUnits("");
  return waiting(resourceResult(rules.dui_resource_remote(requestsFail)));
}
async function controlledFetch(input: Input, init: RequestInit = {}) {
  const urlText: string = typeof input === "string" ? input : (input?.url ?? String(input));
  const absolute = absoluteRequestUrl(urlText);
  if (!absolute) throw new PageTypeError(`Failed to parse URL from ${urlText}`);
  if (credentialedRequest("fetch", absolute)) {
    throw new PageTypeError(
      `Request cannot be constructed from a URL that includes credentials: ${urlText}`,
    );
  }
  const signal = requestSignal(input, init);
  if (signal?.aborted) throw signal.reason;
  const fact = await fetchRequestFacts(input, init, absolute);
  if (signal?.aborted) throw signal.reason;
  const response = await answerFetch(absolute, fact, input, init);
  if (signal?.aborted) throw signal.reason;
  return response;
}
export function installFetch() {
  define("fetch", controlledFetch);
}
