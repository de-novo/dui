import type { RequestFacts } from "./request-facts.mjs";

/** The file of a static build that a request reads. */
export declare function localRequestFile(url: string, facts: RequestFacts): string | null;
