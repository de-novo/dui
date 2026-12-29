import { rules, putUnits } from '../worker-rules.mts';
// IndexedDB keys: their total order and key ranges.
import { window } from '../host/sandbox.mjs';

function idbKeyRank(key) {
  if (typeof key === 'number') return 0;
  if (key instanceof Date || key instanceof window.Date) return 1;
  if (typeof key === 'string') return 2;
  if (ArrayBuffer.isView(key) || key instanceof ArrayBuffer) return 3;
  if (Array.isArray(key)) return 4;
  return 5;
}
function compareStrings(a, b) {
  putUnits(a + b);
  return rules.dui_idb_units(a.length);
}
export function idbCompareKeys(left, right) {
  const leftRank = idbKeyRank(left);
  const rightRank = idbKeyRank(right);
  if (leftRank !== rightRank) return rules.dui_idb_number(leftRank, rightRank);
  if (leftRank === 0) return rules.dui_idb_number(left, right);
  if (leftRank === 1) {
    const a = left.getTime();
    const b = right.getTime();
    // An overridden getTime can return a non-number. Preserve strict
    // equality and the realm's relational coercion in that case.
    if (typeof a !== 'number' || typeof b !== 'number') return a === b ? 0 : a < b ? -1 : 1;
    return rules.dui_idb_number(a, b);
  }
  if (leftRank === 2) return compareStrings(left, right);
  if (leftRank === 3) {
    const a = left instanceof ArrayBuffer ? new Uint8Array(left) : new Uint8Array(left.buffer, left.byteOffset, left.byteLength);
    const b = right instanceof ArrayBuffer ? new Uint8Array(right) : new Uint8Array(right.buffer, right.byteOffset, right.byteLength);
    const length = a.length + b.length;
    const address = rules.dui_utf16(length);
    if (!address) throw new RangeError('Worker input buffer unavailable');
    const units = new Uint16Array(rules.memory.buffer, address, length);
    units.set(a);
    units.set(b, a.length);
    return rules.dui_idb_units(a.length);
  }
  if (leftRank === 4) {
    const len = Math.min(left.length, right.length);
    for (let i = 0; i < len; i += 1) {
      const cmp = idbCompareKeys(left[i], right[i]);
      if (cmp !== 0) return cmp;
    }
    return rules.dui_idb_number(left.length, right.length);
  }
  const a = String(left);
  const b = String(right);
  return compareStrings(a, b);
}
export class SandboxIDBKeyRange {
  constructor(lower, upper, lowerOpen, upperOpen) {
    this.lower = lower;
    this.upper = upper;
    this.lowerOpen = Boolean(lowerOpen);
    this.upperOpen = Boolean(upperOpen);
  }
  includes(key) {
    if (this.lower !== undefined) {
      const cmp = idbCompareKeys(key, this.lower);
      if (!rules.dui_idb_bound(cmp, true, cmp === 0 && Boolean(this.lowerOpen))) return false;
    }
    if (this.upper !== undefined) {
      const cmp = idbCompareKeys(key, this.upper);
      if (!rules.dui_idb_bound(cmp, false, cmp === 0 && Boolean(this.upperOpen))) return false;
    }
    return true;
  }
  static only(value) {
    return new SandboxIDBKeyRange(value, value, false, false);
  }
  static lowerBound(lower, open = false) {
    return new SandboxIDBKeyRange(lower, undefined, open, true);
  }
  static upperBound(upper, open = false) {
    return new SandboxIDBKeyRange(undefined, upper, true, open);
  }
  static bound(lower, upper, lowerOpen = false, upperOpen = false) {
    return new SandboxIDBKeyRange(lower, upper, lowerOpen, upperOpen);
  }
}
