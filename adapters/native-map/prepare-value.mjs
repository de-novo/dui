import { call } from "./rust.mts";

// Preserve false, zero and empty strings. Only the absent result fails.
export const prepareValue = (preparation, value) => call({ preparation, value }) ?? undefined;
