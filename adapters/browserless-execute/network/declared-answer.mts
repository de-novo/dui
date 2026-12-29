// An answer that a state writes down: body, status and headers, as a server would send them.

import { rules } from "../worker-rules.mts";

export type WrittenAnswer = {
  body?: unknown;
  status?: number;
  statusText?: string;
  headers?: Record<string, string | string[]>;
  contentType?: string;
  provenance?: string;
};

/** What the page receives. `body` is null when the answer has none, which is not an empty body. */
export type AnswerParts = {
  status: number;
  statusText: string;
  headers: Headers;
  body: Uint8Array | null;
};

export function isWrittenAnswer(entry: unknown): entry is WrittenAnswer {
  return typeof entry === "object" && entry !== null && ("body" in entry || "status" in entry);
}

function writtenHeaders(answer: WrittenAnswer, hasBody: boolean): Headers {
  const headers = new Headers();
  for (const [name, value] of Object.entries(answer.headers ?? {})) {
    for (const one of Array.isArray(value) ? value : [value]) headers.append(name, one);
  }
  if (!headers.has("content-type") && (hasBody || answer.contentType)) {
    headers.set("content-type", answer.contentType ?? "application/json");
  }
  return headers;
}

export function answerParts(answer: WrittenAnswer, method = "GET"): AnswerParts {
  const status = answer.status ?? 200;
  const { body } = answer;
  const text = typeof body === "string" ? body : JSON.stringify(body);
  const entity = rules.dui_http_entity(
    typeof status === "number" ? status : NaN,
    text !== undefined,
    method === "HEAD",
  );
  return {
    status,
    statusText: answer.statusText ?? "",
    headers: writtenHeaders(answer, entity !== 0),
    // A HEAD request receives the headers of the answer alone.
    body: entity === 2 ? new TextEncoder().encode(text) : null,
  };
}
