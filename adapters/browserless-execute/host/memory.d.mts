type Checkpoint = { checkpoint: string; measuredBytes: number; capBytes: number };
/** What each collection left, when a cap is set. */
export declare function memoryEvidence(): { checkpoints: Checkpoint[] } | undefined;
