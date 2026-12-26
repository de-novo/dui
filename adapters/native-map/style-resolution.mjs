import { call } from "./rust.mts";

// Only the position of a selected source or callback crosses this boundary.
export const resolve = (resolution, value) => call({ resolution, value }) ?? undefined;
