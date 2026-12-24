// Custom-property writes of non-finite lengths, in read order.
import { lastNonFiniteRead, measurementReadCount } from './reads.mjs';

// Correlate custom-property writes with read order, never infer JS data flow.
// Do not stringify application objects or retain style objects in the report.
export const dimensionWrites = [];
export const writesByStyle = new WeakMap();
export let dimensionWritesTruncated = 0;
export function recordDimensionWrite(style, property, value) {
  if (typeof property !== 'string' || !property.startsWith('--') || property.length > 128
      || typeof value !== 'string' || value.length > 2048 || /["'\\/]/.test(value)
      || !/(?:^|[\s,(])[-+]?(?:NaN|Infinity)(?:px|rem|em|vh|vw|%)(?=$|[\s,)])/i.test(value)) return;
  if (dimensionWrites.length >= 32) {
    dimensionWritesTruncated++;
    return;
  }
  const row = { property, afterRead: measurementReadCount, precedingNonFiniteRead: lastNonFiniteRead };
  dimensionWrites.push(row);
  const rows = writesByStyle.get(style) ?? [];
  rows.push(row);
  writesByStyle.set(style, rows);
}
export function dimensionWriteEvidence() {
  if (!dimensionWrites.length) return undefined;
  return { writes: dimensionWrites.map((row) => ({ ...row })), truncated: dimensionWritesTruncated };
}
