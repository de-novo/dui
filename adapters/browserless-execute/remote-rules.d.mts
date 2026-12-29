export type RemoteEntry = {
  status: string;
  sha256?: string;
  finalUrl?: string;
  contentType?: string;
};
export type CorsDecision = {
  outcome: "accepted" | "opaque" | "refused" | "unavailable";
  reason?: string;
};
export declare function remoteBodyBytes(entry: RemoteEntry): Uint8Array | null;
export declare function corsDecision(
  entry: RemoteEntry,
  url: string,
  request: { initiator: string; mode: string; credentialsMode: string; origin: string },
): CorsDecision;
export declare function mimeEssence(type: unknown): string | null;
