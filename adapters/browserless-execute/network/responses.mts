import { networkRules, putUnits, rules } from "../worker-rules.mts";
import type { WrittenAnswer } from "./declared-answer.mts";
import type { RequestFacts } from "./request-facts.mts";

export type DeclaredResource = {
  written?: WrittenAnswer;
  provenance?: string;
  /** Whether the state lets this address fail, or every request. */
  failed?: "declared" | "state";
  /** The state holds the written answer back. */
  waits?: boolean;
  unknown?: boolean;
};
import type { RemoteEntry } from "../remote-rules.mjs";
// Response objects for declared, local and recorded answers.
import { remoteBodyBytes } from "../remote-rules.mjs";
import { readArtifact, servedContentType } from "../host/artifacts.mjs";
import { answerParts, isWrittenAnswer } from "./declared-answer.mts";
import { requestsFail, requestsWait } from "./request-mode.mts";
import { crossOriginUrl, resourceEntry } from "./served-resources.mts";

function defineResponseFacts(response: Response, facts: Record<string, unknown>) {
  for (const [name, value] of Object.entries(facts)) {
    Object.defineProperty(response, name, { value, configurable: true, enumerable: true });
  }
  return response;
}
export function opaqueResponse() {
  const response = new globalThis.Response(null, { status: 200 });
  return defineResponseFacts(response, {
    type: "opaque",
    url: "",
    status: 0,
    statusText: "",
    ok: false,
    redirected: false,
    headers: new globalThis.Headers(),
  });
}
/** Which fields of a recording the page sees. The recording owns the values. */
export function recordedFields(entry: RemoteEntry, url: string, xhr: boolean) {
  const { contentType, finalUrl } = entry;
  const typed = typeof contentType === "string";
  putUnits(typeof finalUrl === "string" ? `${url}\0${finalUrl}` : url);
  const fields = rules.dui_exchange_recorded(xhr, typed, typed && contentType !== "");
  const { TYPE, FINAL_URL, REDIRECTED } = networkRules.recorded;
  return {
    contentType: fields & TYPE ? contentType : undefined,
    url: fields & FINAL_URL ? finalUrl! : url,
    redirected: Boolean(fields & REDIRECTED),
  };
}
export function remoteScriptResponse(entry: RemoteEntry, url: string) {
  const bytes = remoteBodyBytes(entry) ?? Buffer.alloc(0);
  const seen = recordedFields(entry, url, false);
  const headers: Record<string, string> = {};
  if (seen.contentType !== undefined) headers["content-type"] = seen.contentType;
  const response = withResponseUrl(
    new globalThis.Response(bytes as BodyInit, { status: 200, headers }),
    seen.url,
  );
  return defineResponseFacts(response, {
    type: "cors",
    redirected: seen.redirected,
  });
}

export function withResponseUrl(response: Response, url: string, type?: string): Response {
  if (type) defineResponseFacts(response, { type });
  Object.defineProperty(response, "url", { value: url, configurable: true, enumerable: true });
  const originalClone = response.clone.bind(response);
  Object.defineProperty(response, "clone", {
    value: () => withResponseUrl(originalClone(), url, type),
    configurable: true,
    writable: true,
  });
  return response;
}
/** What `file` answers at the address `url`. The page never learns where dui keeps the file. */
export function responseFor(file: string, url: string) {
  const bytes = readArtifact(file);
  return withResponseUrl(
    new globalThis.Response(bytes as BodyInit, {
      status: 200,
      headers: servedContentType(file) ? { "content-type": servedContentType(file)! } : {},
    }),
    url,
    "basic",
  );
}

/** A cross-origin answer that the page asked for without CORS tells it nothing. */
export function declaredResponse(
  written: WrittenAnswer,
  urlText: string,
  fact: RequestFacts | null = null,
) {
  const crossOrigin = crossOriginUrl(urlText);
  const kind = rules.dui_response_kind(crossOrigin, fact?.mode === "no-cors");
  if (kind === 2) return opaqueResponse();
  const { body, ...init } = answerParts(written, fact?.method);
  return withResponseUrl(
    new globalThis.Response(body as BodyInit | null, init),
    urlText,
    kind === 1 ? "cors" : "basic",
  );
}
/**
 * What the selected state says about a request: a written answer, a failure, or nothing known. A
 * request of a script comes with its facts; an image or a style has none and is no backend's answer.
 */
export function declaredResource(
  urlText: string,
  fact: RequestFacts | null = null,
): DeclaredResource {
  const exact = resourceEntry(urlText, fact);
  const outcome =
    networkRules.answers[
      rules.dui_declared_answer(
        !!fact && exact !== undefined,
        requestsWait,
        requestsFail,
        exact === "failed",
        exact === "unknown",
        isWrittenAnswer(exact),
      )
    ];
  if (outcome === "waiting") return { waits: true };
  if (outcome === "state") return { failed: "state" };
  if (outcome === "failed") return { failed: "declared" };
  if (outcome === "unknown") return { unknown: true };
  if (outcome !== "written" || !isWrittenAnswer(exact)) return {};
  return {
    written: exact,
    provenance: typeof exact.provenance === "string" ? exact.provenance : "mock",
  };
}
export function answerDeclaredResource(urlText: string, fact: RequestFacts | null = null) {
  const { written, ...rest } = declaredResource(urlText, fact);
  return written ? { ...rest, response: declaredResponse(written, urlText, fact) } : rest;
}
