export type Read = {
  api: string;
  xpath: string;
  status: string;
  /** The number of its lookup. A read whose answer needs no box has none. */
  lookupIndex?: number;
  repeatOf?: number;
};

export const measurementReads: Read[];
export function forgetReads(isKept: (read: Read, at: number) => boolean): void;
