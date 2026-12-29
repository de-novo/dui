// Bindings of the Rust Android readers. The caller owns sibling lookup.
import { call } from "./rust.mts";
import { readers } from "./inputs.mts";
export { NOTHING } from "./inputs.mts";
type Fields = Record<string, any>;

export const ANDROID_KINDS = new Set(call({ android: "names" }));
export const VIEW_KINDS = new Set(call({ android: "viewNames" }));
export const androidValue = (android: unknown, value: unknown, binding?: Fields) =>
  readers("androidValue", android, value, binding);
export const modelGap = (value: unknown, size: unknown) => androidValue("gap", { value, size });
export const convertAndroid = (
  kind: string,
  value: unknown,
  unit: unknown,
  options?: Fields,
  binding?: Fields,
) => readers("convertAndroid", kind, value, unit, options, binding);
export const convertView = (
  kind: string,
  value: unknown,
  unit: unknown,
  options: Fields,
  binding?: Fields,
) => readers("convertView", kind, value, unit, options, binding);
export const selection = (select: unknown, observations: unknown) =>
  readers("accept", androidValue({ select }, observations));
export const tonalScheme = (seed: unknown, { style, scheme }: Fields, facts: unknown) =>
  androidValue("scheme", { seed, style, scheme, facts });
