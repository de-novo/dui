import { resolve } from "node:path";
import { option } from "./chrome-models.mjs";

// An absent flag uses the default. A final flag without its argument does not.
export function optionPath(flag: string, fallback: string) {
  const value = option(flag, fallback);
  if (value === undefined) throw new Error("expected a path after " + flag);
  return resolve(value);
}
