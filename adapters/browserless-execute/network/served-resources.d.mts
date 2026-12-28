import type { RemoteEntry } from "../remote-rules.mjs";

export declare function documentBaseUrl(): string;
/** The address a request of the page goes to, without its fragment. */
export declare function absoluteRequestUrl(address: string): string | null;
export declare function executedOrigin(): string;
export declare function resolveLocal(
  url: string,
  exactRoot: boolean,
  destination: string,
  served: () => null,
): string | null;
export declare function remoteResourceEntry(url: string): RemoteEntry | undefined;
