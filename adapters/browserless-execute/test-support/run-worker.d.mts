type NetworkEntry = { url: string; type: string; reason?: string; source?: string };
export type WorkerReport = {
  html: string;
  errors: unknown[];
  missingBrowserApis?: string[];
  routing: { addressReads: { hash: boolean; pathname: boolean } };
  signIn?: {
    address: string;
    filled: boolean;
    outcome?: string;
    asked?: string[];
    stored?: Record<string, Record<string, string>>;
  };
  network: Record<"answered" | "pending" | "failed", NetworkEntry[]>;
};
export type WorkerOptions = {
  state?: object;
  files?: Record<string, string | Uint8Array>;
  /** The measured boxes of the document. */
  boxes?: object;
};
/** The report of one execution of `html`. */
export declare function runWorker(html: string, options?: WorkerOptions): WorkerReport;
/** What `script` returns inside the document, passed through JSON. */
export declare function evaluateInDocument(script: string, options?: WorkerOptions): unknown;
