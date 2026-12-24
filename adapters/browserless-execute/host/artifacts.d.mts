/** What the shell says about the state to execute. */
export declare const state: { environment?: { requests?: "waiting" | "failed" } };
export declare function readArtifact(file: string): Uint8Array;
export declare function servedContentType(file: string): string | null | undefined;
