export declare function captureRequestedTimeSnapshot(
  kind: "settle" | "time",
  timeMs: number | null,
): Promise<void>;
export declare function captureRest(): Promise<void>;
