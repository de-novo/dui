import { networkRules, putUnits, readUnits, rules } from "../worker-rules.mts";
import type { NetworkFact } from "./ledger.mts";

export type RequestFacts = {
  method: string;
  mode: string;
  credentials: string;
  hasAuthorHeaders: boolean;
  hasBody: boolean;
  explicitCredentials: boolean;
  graphql?: { query: string; operationName: string | null };
  graphqlBody?: string;
};
export type BodyEvidence =
  | { status: "text"; text: string }
  | { status: "absent" | "unsupported-body" | "body-over-limit" };
export type Input = Partial<
  Pick<
    Request,
    "method" | "mode" | "credentials" | "signal" | "integrity" | "body" | "clone" | "url"
  >
> & { headers?: HeadersInit };
// The facts of a request that decide whether a recorded answer may be used.
import { network } from "./ledger.mts";
import { executedOrigin } from "./served-resources.mts";

// Only the presence of author headers matters for fixed-request replay.
// Normalize HeadersInit once, including tuple lists and cross-realm iterables.
// An unreadable list cannot prove an ordinary, header-free GET.
function headerList(read: () => HeadersInit | null | undefined) {
  const { UNDEFINED, NULL, EMPTY, PRESENT, UNREADABLE } = networkRules.headers;
  try {
    const headers = read();
    if (headers == null) return headers === null ? NULL : UNDEFINED;
    return new globalThis.Headers(headers).keys().next().done ? EMPTY : PRESENT;
  } catch {
    return UNREADABLE;
  }
}
function hasAuthorHeaders(input: Input, init?: RequestInit) {
  const own = headerList(() => init?.headers);
  let author = rules.dui_exchange_author_headers(own, -1);
  if (author < 0)
    author = rules.dui_exchange_author_headers(
      own,
      headerList(() => input?.headers),
    );
  return author === 1;
}
const TEXT = networkRules.bodies.indexOf("text");
const OVER_LIMIT = networkRules.bodies.indexOf("body-over-limit");

// The page can hand over a short view of a larger buffer. Copy only its bytes.
function decodeBody(bytes: Uint8Array) {
  const address = rules.dui_exchange_buffer(bytes.byteLength);
  if (!address) throw new RangeError("Request body buffer unavailable");
  try {
    new Uint8Array(rules.memory.buffer, address, bytes.byteLength).set(bytes);
    const length = rules.dui_exchange_decode();
    return readUnits(rules.dui_exchange_result(), length);
  } finally {
    rules.dui_exchange_release();
  }
}
const evidence = (code: number) =>
  ({ status: networkRules.bodies[code] }) as Exclude<BodyEvidence, { status: "text" }>;
export function requestBodyText(body: unknown): BodyEvidence {
  if (body === undefined || body === null) return evidence(rules.dui_exchange_body(0));
  if (typeof body === "string") {
    if (!rules.dui_exchange_admits(body.length)) return evidence(OVER_LIMIT);
    putUnits(body);
    const code = rules.dui_exchange_body(1);
    return code === TEXT ? { status: "text", text: body } : evidence(code);
  }
  if (!(body instanceof ArrayBuffer) && !ArrayBuffer.isView(body))
    return evidence(rules.dui_exchange_body(2));
  if (!rules.dui_exchange_admits(body.byteLength)) return evidence(OVER_LIMIT);
  // A transferred ArrayBuffer reads as empty, but no view of it can be made.
  const bytes = ArrayBuffer.isView(body)
    ? new Uint8Array(body.buffer, body.byteOffset, body.byteLength)
    : new Uint8Array(body.byteLength ? body : []);
  return { status: "text", text: decodeBody(bytes) };
}

function object(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value);
}
function parameter(text: string | null) {
  if (!text) return 1;
  try {
    return Number(object(JSON.parse(text)));
  } catch {
    return -1;
  }
}
function query(query: unknown, operation: unknown, code: number) {
  if (code) return { graphqlBody: networkRules.graphql[code] };
  return {
    graphql: { query: query as string, operationName: (operation ?? null) as string | null },
  };
}
export function graphqlEvidenceFor(
  method: string,
  urlText: string,
  body?: BodyEvidence,
): Pick<RequestFacts, "graphql" | "graphqlBody"> {
  if (method === "GET") {
    let params;
    try {
      params = new URL(urlText).searchParams;
    } catch {
      return {};
    }
    if (!params.has("query")) return {};
    const duplicates = ["query", "operationName", "variables", "extensions"].reduce(
      (mask, name, i) => (params.getAll(name).length > 1 ? mask | (1 << i) : mask),
      0,
    );
    const variables = duplicates ? 1 : parameter(params.get("variables"));
    const extensions = duplicates || variables !== 1 ? 1 : parameter(params.get("extensions"));
    return query(
      params.get("query"),
      params.get("operationName") || null,
      rules.dui_query_error(true, true, true, true, variables, extensions, duplicates),
    );
  }
  if (!body || body.status === "absent") return {};
  if (body.status !== "text") return { graphqlBody: body.status };
  let parsed: unknown;
  try {
    parsed = JSON.parse(body.text);
  } catch {
    return { graphqlBody: "invalid-json" };
  }
  const value = object(parsed) ? parsed : {};
  const own = (key: string) => (Object.hasOwn(value, key) ? value[key] : undefined);
  const operation = own("operationName");
  const valid = (key: string) => Number(own(key) == null || object(own(key)));
  return query(
    own("query"),
    operation,
    rules.dui_query_error(
      object(parsed),
      Object.hasOwn(value, "query"),
      typeof own("query") === "string",
      operation == null || typeof operation === "string",
      valid("variables"),
      valid("extensions"),
      0,
    ),
  );
}
export async function fetchRequestFacts(
  input: Input,
  init: RequestInit | undefined,
  urlText: string,
) {
  const hasOwnBody = init && Object.prototype.hasOwnProperty.call(init, "body");
  let body: unknown = hasOwnBody ? init?.body : input?.body;
  let bodyEvidence = requestBodyText(body);
  const status = networkRules.bodies.indexOf(bodyEvidence.status);
  if (
    rules.dui_exchange_reads_clone(status, Boolean(hasOwnBody)) &&
    typeof input?.clone === "function"
  ) {
    try {
      body = await input.clone().text();
      bodyEvidence = requestBodyText(body);
    } catch {
      // A body that was read already, or fails, stays unsupported evidence.
    }
  }
  const method = String(init?.method ?? input?.method ?? "GET").toUpperCase();
  const mode = String(init?.mode ?? input?.mode ?? "cors");
  const credentials = String(init?.credentials ?? input?.credentials ?? "same-origin");
  return {
    method,
    mode,
    credentials,
    hasAuthorHeaders: hasAuthorHeaders(input, init),
    hasBody: body !== undefined && body !== null,
    explicitCredentials: credentials === "include",
    ...graphqlEvidenceFor(method, urlText, bodyEvidence),
  };
}
export function elementRequestFacts(element: Element, initiator: string) {
  const crossorigin = element.getAttribute?.("crossorigin");
  const index = rules.dui_element_request(
    crossorigin != null,
    crossorigin?.toLowerCase() === "use-credentials",
  );
  const [mode, credentials, explicitCredentials] = networkRules.elements[index] as [
    string,
    string,
    boolean,
  ];
  return {
    initiator,
    method: "GET",
    mode,
    credentials,
    headers: [],
    hasBody: false,
    explicitCredentials,
  };
}
// Never resolve embedded credentials to a public file or copy them to the
// request ledger. A failed request has no candidate for the host to replay.
export function credentialedRequest(type: string, absolute: string) {
  const url = new URL(absolute);
  if (!url.username && !url.password) return false;
  network.failed.push({ type, url: url.origin, reason: "URL credentials are unsupported" });
  return true;
}
function reason(fact: RequestFacts, url?: URL) {
  const http = !url || url.protocol === "http:" || url.protocol === "https:";
  const code = rules.dui_replay_reason(
    http,
    fact.method === "GET",
    !!fact.hasBody,
    !!fact.hasAuthorHeaders,
    !!url && url.origin === executedOrigin(),
    !!url && fact.credentials === "include" && fact.explicitCredentials !== false,
  );
  return networkRules.reasons[code] || null;
}
export function incompatibleRequestReason(fact: RequestFacts) {
  return reason(fact);
}
export function ineligibleRemoteRequestReason(fact: RequestFacts, urlText: string) {
  let url;
  try {
    url = new URL(urlText);
  } catch {
    return "the request URL is invalid";
  }
  return reason(fact, url);
}
export function pendingRemoteRequest(
  type: string,
  url: string,
  fact: RequestFacts,
  reason?: string,
): NetworkFact {
  const entry = {
    url,
    type,
    method: fact.method,
    mode: fact.mode,
    credentials: fact.credentials,
    hasAuthorHeaders: fact.hasAuthorHeaders,
    hasBody: fact.hasBody,
    explicitCredentials: fact.explicitCredentials,
    init: { method: fact.method },
    ...(fact.graphql ? { graphql: fact.graphql } : {}),
    ...(fact.graphqlBody ? { graphqlBody: fact.graphqlBody } : {}),
    ...(reason ? { reason } : {}),
  };
  network.pending.push(entry);
  return entry;
}
