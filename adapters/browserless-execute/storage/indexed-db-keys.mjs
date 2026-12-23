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
export function idbCompareKeys(left, right) {
  const leftRank = idbKeyRank(left);
  const rightRank = idbKeyRank(right);
  if (leftRank !== rightRank) return leftRank < rightRank ? -1 : 1;
  if (leftRank === 0) return left === right ? 0 : (left < right ? -1 : 1);
  if (leftRank === 1) {
    const a = left.getTime();
    const b = right.getTime();
    return a === b ? 0 : (a < b ? -1 : 1);
  }
  if (leftRank === 2) return left === right ? 0 : (left < right ? -1 : 1);
  if (leftRank === 3) {
    const a = left instanceof ArrayBuffer ? new Uint8Array(left) : new Uint8Array(left.buffer, left.byteOffset, left.byteLength);
    const b = right instanceof ArrayBuffer ? new Uint8Array(right) : new Uint8Array(right.buffer, right.byteOffset, right.byteLength);
    const len = Math.min(a.length, b.length);
    for (let i = 0; i < len; i += 1) {
      if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
    }
    return a.length === b.length ? 0 : (a.length < b.length ? -1 : 1);
  }
  if (leftRank === 4) {
    const len = Math.min(left.length, right.length);
    for (let i = 0; i < len; i += 1) {
      const cmp = idbCompareKeys(left[i], right[i]);
      if (cmp !== 0) return cmp;
    }
    return left.length === right.length ? 0 : (left.length < right.length ? -1 : 1);
  }
  const a = String(left);
  const b = String(right);
  return a === b ? 0 : (a < b ? -1 : 1);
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
      if (cmp < 0 || (cmp === 0 && this.lowerOpen)) return false;
    }
    if (this.upper !== undefined) {
      const cmp = idbCompareKeys(key, this.upper);
      if (cmp > 0 || (cmp === 0 && this.upperOpen)) return false;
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
