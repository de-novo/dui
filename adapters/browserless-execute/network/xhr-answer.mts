// What answers an XMLHttpRequest: a written answer, a file of the build, or a recorded response.
import { networkRules, putUnits, resourceResult, rules } from "../worker-rules.mts";
import { corsDecision, remoteBodyBytes } from "../remote-rules.mjs";
import { servedMode } from "../host/options.mts";
import { readArtifact, servedContentType } from "../host/artifacts.mjs";
import { answerParts, type AnswerParts } from "./declared-answer.mts";
import { localRequestFile } from "./fetch.mts";
import { network, type NetworkFact } from "./ledger.mts";
import { observingReplay } from "./replay-requests.mts";
import {
  credentialedRequest,
  ineligibleRemoteRequestReason,
  pendingRemoteRequest,
  type RequestFacts,
} from "./request-facts.mts";
import { recordStateFailure, requestsFail } from "./request-mode.mts";
import { declaredResource, recordedFields } from "./responses.mts";
import { executedOrigin, remoteResourceEntry } from "./served-resources.mts";

const type = "XMLHttpRequest";

export type RequestAnswer =
  | { kind: "answer"; parts: AnswerParts; url: string }
  | { kind: "network-error" }
  | { kind: "waiting"; entry: NetworkFact };

const networkError: RequestAnswer = { kind: "network-error" };

function success(body: Uint8Array, contentType: string | null | undefined, url: string) {
  const headers = new Headers(contentType ? { "content-type": contentType } : {});
  return { kind: "answer", parts: { status: 200, statusText: "", headers, body }, url } as const;
}

function waits(url: string, facts: RequestFacts, reason: string): RequestAnswer {
  return { kind: "waiting", entry: pendingRemoteRequest(type, url, facts, reason) };
}

function recordedAnswer(url: string, facts: RequestFacts): RequestAnswer {
  const waiting = (reason: string) => waits(url, facts, reason);
  const unanswered = (reason: string): RequestAnswer => {
    if (!requestsFail) return waiting(reason);
    recordStateFailure(type, url, facts, reason);
    return networkError;
  };
  const ineligible = ineligibleRemoteRequestReason(facts, url);
  // XHR always uses CORS, so the same-origin rejection of fetch cannot apply.
  const fallback =
    networkRules.fallback[
      rules.dui_fetch_fallback(!!ineligible, requestsFail, false, false, servedMode)
    ];
  if (ineligible && fallback === "fail") return unanswered(ineligible);
  if (fallback !== "recording") return waiting(ineligible ?? "no recorded remote response");
  const remote = remoteResourceEntry(url);
  // Only built pages can replay a public response for a script request.
  if (!remote) return waiting("no recorded remote response");
  const decision = corsDecision(remote, url, {
    initiator: type,
    mode: "cors",
    credentialsMode: facts.credentials,
    origin: executedOrigin(),
  });
  const record = {
    url,
    type,
    source: "remote-resource",
    sha256: remote.sha256,
    finalUrl: remote.finalUrl,
  };
  putUnits(decision.outcome);
  const action = resourceResult(rules.dui_resource_remote(requestsFail));
  if (action === "accepted") {
    network.answered.push(record);
    const bytes = remoteBodyBytes(remote) ?? new Uint8Array();
    const seen = recordedFields(remote, url, true);
    return success(bytes, seen.contentType, seen.url);
  }
  if (action === "refused") {
    network.failed.push({ ...record, reason: decision.reason });
    return networkError;
  }
  return unanswered(decision.reason ?? "the recorded response cannot be read");
}

/** Finds the answer and records it. The page has not seen anything of it yet. */
export function answerRequest(url: string, facts: RequestFacts): RequestAnswer {
  if (url.startsWith("blob:")) return waits(url, facts, "blob URL unavailable for XMLHttpRequest");
  if (credentialedRequest(type, url)) return networkError;
  const declared = declaredResource(url, facts);
  if (declared.written) {
    const parts = answerParts(declared.written, facts.method);
    network.answered.push({
      url,
      type,
      source: "declared",
      provenance: declared.provenance,
      ...(observingReplay ? { status: parts.status } : {}),
    });
    return { kind: "answer", parts, url };
  }
  if (declared.failed) {
    network.failed.push({ url, type, source: declared.failed });
    return networkError;
  }
  if (declared.waits) return waits(url, facts, "the state holds the written answer back");
  const file = localRequestFile(url, facts);
  if (file) {
    network.answered.push({ url, type, source: "local-file", file });
    return success(readArtifact(file), servedContentType(file), url);
  }
  return recordedAnswer(url, facts);
}
