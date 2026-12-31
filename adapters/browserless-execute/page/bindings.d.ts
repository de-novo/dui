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

type Picture = {
  bytes?: Uint8Array;
  contentType?: string;
  file?: string;
  loaded?: true;
  dimensions?: null;
  failed?: true;
  waits?: true;
  reason?: string;
};
/** Whether the state lets this request fail. It is recorded then. */
export declare function requestFails(kind: string, url: string): boolean;
export declare function answerPicture(element: Element, kind: string, url: string): Picture;
export declare function releasePicture(element: Element): void;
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

type SheetDecision = {
  outcome: "accepted" | "refused" | "unknown";
  contentType?: string;
  reason?: string;
};
export declare function absoluteRequestUrl(url: string): string | null;
export declare function bindWindowForResources(window: Window): void;
export declare function crossOriginUrl(url: string): boolean;
export declare function documentBaseUrl(): string;
export declare function executedOrigin(): string;
export declare function fetchLocal(
  url: string,
  exactRoot: boolean,
  destination?: string,
): string | null;
export declare function linkedSheetText(
  node: Element,
  sheet: CSSStyleSheet | null,
): { status: string; source: string; cssText?: string; [field: string]: unknown };
export declare function remoteResourceEntry(url: string): any;
export declare function resolveLocal(
  url: string,
  exactRoot?: boolean,
  destination?: string,
  ask?: (url: string, destination: string) => { file: string } | null,
): string | null;
export declare function resourceEntry(url: string): any;
export declare function sheetHasChanged(
  original: object | undefined,
  written: boolean,
  disabled: boolean,
  first: object | undefined,
  now: object,
): boolean;
export declare function stylesheetFetchOwner(element: Element): boolean;
export declare function stylesheetResponseDecision(
  file: string,
  href: string,
  document: Document,
): SheetDecision;
