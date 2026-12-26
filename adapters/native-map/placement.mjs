// The host supplies measured facts and attaches source information after placement.
import { call } from "./rust.mts";
import { Missing } from "./missing-fact.mjs";

export function place(placement, value, decode) {
  const result = call({ placement, value }, undefined, decode);
  if (result?.error) throw new Missing(result.error);
  return result;
}

// The arithmetic operators of the SDK host coerce percentages and ratios.
// Keep their exceptional values distinct from omitted observations across JSON.
export function measurement(value) {
  const x = +value;
  return Object.is(x, -0) ? "-0" : Number.isFinite(x) ? x : String(x);
}

const restore = (_, value) => typeof value?.$dimension === "string" ? Number(value.$dimension) : value;
export function display(operation, value) {
  return place({ display: operation }, value, restore);
}

// Unchanged arguments of a pager may include callbacks. Keep them and the
// source attached by like() in the original host.
export function placed(rows, like, original) {
  if (rows === null) return {};
  return { gives: rows.map(({ path, value, original: retain, ...more }) => like(path, retain ? original : value, more)) };
}
