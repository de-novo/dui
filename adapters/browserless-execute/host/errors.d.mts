export type ErrorEvidence = { type?: string; name?: string; message: string; stack?: string };
export declare const errors: ErrorEvidence[];
export declare const uncaughtErrors: ErrorEvidence[];
export declare const runtimeFaults: ErrorEvidence[];
export declare const reportedErrors: ErrorEvidence[];
export declare const loggedErrors: ErrorEvidence[];
export declare function serializeError(error: unknown, extra?: { type?: string }): ErrorEvidence;
