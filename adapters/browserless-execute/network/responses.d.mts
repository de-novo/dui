import type { WrittenAnswer } from "./declared-answer.mts";
import type { RequestFacts } from "./request-facts.mjs";

export type DeclaredResource = {
  written?: WrittenAnswer;
  provenance?: string;
  /** Whether the state lets this address fail, or every request. */
  failed?: "declared" | "state";
  /** The state holds the written answer back. */
  waits?: boolean;
  unknown?: boolean;
};
/** What the selected state says about a request. */
export declare function declaredResource(
  url: string,
  facts?: RequestFacts | null,
): DeclaredResource;
export declare function responseFor(file: string): Response;
