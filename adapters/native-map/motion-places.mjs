// Explicit coordinate pairs are already resolved SDK values.
import { isRecord, prepare } from "./motion-table.mjs";

export function pointOf(value, rtl) {
  if (Array.isArray(value)) return value;
  return prepare("point", { value: isRecord(value) ? value : String(value), rtl: !!rtl });
}
