import type { Picture } from "./pixels.mts";

export function marks(a: Picture, b: Picture, limit: number): Uint8Array;
export function exactMarks(a: Picture, b: Picture, limit: number): Uint8Array;
