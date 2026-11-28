// Paint from a lowered plan and the frozen context only.
// This module does not read the oracle, the stylesheet, or a measured used value.
import { appliedDeclaration, usedLength } from "./read.mjs";

export function px(value) {
  if (typeof value !== "number" || !Number.isFinite(value)) return null;
  return `${value}px`;
}

export function lengthDeclaration(row, context, mode) {
  if (mode === "applied") {
    const value = appliedDeclaration(row.fields);
    return value ? { property: row.property, value, diagnostic: null } : { property: row.property, value: null, diagnostic: "missing-unit" };
  }
  const resolved = usedLength(row.fields, context, row.property);
  if (resolved == null) return { property: row.property, value: null, diagnostic: "unresolved-basis" };
  return { property: row.property, value: px(resolved), diagnostic: null, px: resolved };
}
