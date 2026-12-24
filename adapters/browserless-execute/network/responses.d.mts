import type { WrittenAnswer } from "./declared-answer.mts";
import type { RequestFacts } from "./request-facts.mjs";

export type DeclaredResource = {
  written?: WrittenAnswer;
  provenance?: string;
  failed?: boolean;
  unknown?: boolean;
};
/** What the selected state says about a request. */
export declare function declaredResource(
  url: string,
  facts?: RequestFacts | null,
): DeclaredResource;
