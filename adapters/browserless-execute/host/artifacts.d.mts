/** What the host selected for this execution. */
export declare const state: {
  media?: Record<string, string>;
  environment?: { requests?: "waiting" | "failed" };
  [name: string]: unknown;
};
export declare function readArtifact(file: string): Uint8Array;
export declare function servedContentType(file: string): string | null | undefined;
/** Whether `file` lies in the folder of the page. */
export declare function insideRoot(file: string, base?: string): boolean;
