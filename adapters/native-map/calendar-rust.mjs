// Dates stay on the host. Send only the UTC instants and rule fields that
// a calculation needs, never a whole application object or its callbacks.
import { call } from "./rust.mts";

export const prepare = (calendar, value) => call({ calendar, value }) ?? undefined;

export const instant = (date) => date?.getTime();
export const yearOf = (date) => date?.getUTCFullYear();
