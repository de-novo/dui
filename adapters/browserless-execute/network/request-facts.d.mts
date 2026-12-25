import type { NetworkFact } from "./ledger.mjs";

export type RequestFacts = {
  method: string;
  mode: string;
  credentials: string;
  hasAuthorHeaders: boolean;
  /** The headers of the page, if any, ask for no other bytes of a file. */
  headersKeepFile: boolean;
  hasBody: boolean;
  explicitCredentials: boolean;
  graphql?: { query: string; operationName: string | null };
  graphqlBody?: string;
};
export type BodyEvidence = { status: string };
export declare function requestBodyText(body: unknown): BodyEvidence;
export declare function graphqlEvidenceFor(
  method: string,
  url: string,
  body: BodyEvidence,
): Pick<RequestFacts, "graphql" | "graphqlBody">;
export declare function credentialedRequest(type: string, url: string): boolean;
export declare function ineligibleRemoteRequestReason(
  facts: RequestFacts,
  url: string,
): string | null;
/** Records a request that nothing answers. */
export declare function pendingRemoteRequest(
  type: string,
  url: string,
  facts: RequestFacts,
  reason: string,
): NetworkFact;
