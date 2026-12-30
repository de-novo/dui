import type { NetworkFact } from "../network/ledger.mts";
import type { RequestFacts } from "../network/request-facts.mts";

type Written = { body?: unknown; status?: number };
type Declared = {
  failed?: "declared" | "state";
  waits?: boolean;
  unknown?: boolean;
  provenance?: string;
  response?: Response;
};

export declare function initSync(module: { module: BufferSource }): void;
export declare function installFetch(host: object): void;
export declare function installXhr(): void;
export declare function hasLostCall(): boolean;

export declare function answerDeclaredResource(url: string): Declared;
export declare function elementRequestFacts(
  element: Element,
  initiator: string,
): Omit<RequestFacts, "hasAuthorHeaders"> & { initiator: string; headers: never[] };
export declare function fetchRequestFacts(
  input: Request,
  init: RequestInit | undefined,
  url: string,
): Promise<RequestFacts>;
export declare function ineligibleRemoteRequestReason(
  facts: RequestFacts,
  url: string,
): string | null;
export declare function isWrittenAnswer(entry: unknown): entry is Written;
export declare function localRequestFile(url: string, facts: RequestFacts): string | null;
export declare function pendingRemoteRequest(
  type: string,
  url: string,
  facts: RequestFacts,
  reason?: string,
): NetworkFact;
export declare function responseFor(file: string, url: string): Response;
export declare function waitForAnswer(
  entry: NetworkFact,
  signal: AbortSignal | null | undefined,
): Promise<never>;
