// The host supplies measured facts and attaches source information after placement.
import { call } from "./rust.mts";
import { Missing } from "./missing-fact.mjs";

export function place(placement, value) {
  const result = call({ placement, value });
  if (result?.error) throw new Missing(result.error);
  return result;
}
