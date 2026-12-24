// DOMMatrix and DOMPoint.
import { define, window } from '../host/sandbox.mjs';

export function normalizeMatrix2D(init) {
  if (init === undefined || init === null) return [1, 0, 0, 1, 0, 0];
  if (typeof init === 'string') {
    const trimmed = init.trim();
    if (!trimmed || trimmed === 'none') return [1, 0, 0, 1, 0, 0];
    const match = /^matrix\(\s*([^)]+)\s*\)$/i.exec(trimmed);
    if (match) {
      const nums = match[1].split(/[\s,]+/).map(Number);
      if (nums.length === 6 && nums.every(Number.isFinite)) return nums;
    }
    throw new window.DOMException(`Failed to parse '${init}' as a DOMMatrix`, 'SyntaxError');
  }
  if (Array.isArray(init) || ArrayBuffer.isView(init)) {
    const nums = Array.from(init, Number);
    if (nums.length === 6) return nums;
    if (nums.length === 16) return [nums[0], nums[1], nums[4], nums[5], nums[12], nums[13]];
    throw new window.TypeError('DOMMatrix sequence must contain 6 or 16 numbers');
  }
  if (typeof init === 'object') {
    return [
      Number(init.a ?? init.m11 ?? 1),
      Number(init.b ?? init.m12 ?? 0),
      Number(init.c ?? init.m21 ?? 0),
      Number(init.d ?? init.m22 ?? 1),
      Number(init.e ?? init.m41 ?? 0),
      Number(init.f ?? init.m42 ?? 0),
    ];
  }
  return [1, 0, 0, 1, 0, 0];
}

export function multiply2D(left, right) {
  return [
    left[0] * right[0] + left[2] * right[1],
    left[1] * right[0] + left[3] * right[1],
    left[0] * right[2] + left[2] * right[3],
    left[1] * right[2] + left[3] * right[3],
    left[0] * right[4] + left[2] * right[5] + left[4],
    left[1] * right[4] + left[3] * right[5] + left[5],
  ];
}

const matrixStorage = new WeakMap();
class RecordingDOMMatrixReadOnly {
  constructor(init) {
    matrixStorage.set(this, normalizeMatrix2D(init));
  }
  get [Symbol.toStringTag]() { return 'DOMMatrixReadOnly'; }
  get a() { return matrixStorage.get(this)[0]; }
  get b() { return matrixStorage.get(this)[1]; }
  get c() { return matrixStorage.get(this)[2]; }
  get d() { return matrixStorage.get(this)[3]; }
  get e() { return matrixStorage.get(this)[4]; }
  get f() { return matrixStorage.get(this)[5]; }
  get m11() { return this.a; }
  get m12() { return this.b; }
  get m13() { return 0; }
  get m14() { return 0; }
  get m21() { return this.c; }
  get m22() { return this.d; }
  get m23() { return 0; }
  get m24() { return 0; }
  get m31() { return 0; }
  get m32() { return 0; }
  get m33() { return 1; }
  get m34() { return 0; }
  get m41() { return this.e; }
  get m42() { return this.f; }
  get m43() { return 0; }
  get m44() { return 1; }
  get is2D() { return true; }
  get isIdentity() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return a === 1 && b === 0 && c === 0 && d === 1 && e === 0 && f === 0;
  }
  multiply(other) { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), normalizeMatrix2D(other))); }
  translate(tx = 0, ty = 0) { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [1, 0, 0, 1, Number(tx) || 0, Number(ty) || 0])); }
  scale(sx = 1, sy = sx) { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [Number(sx), 0, 0, Number(sy), 0, 0])); }
  rotate(rotZ = 0) {
    const rad = (Number(rotZ) * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [cos, sin, -sin, cos, 0, 0]));
  }
  flipX() { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [-1, 0, 0, 1, 0, 0])); }
  flipY() { return new RecordingDOMMatrix(multiply2D(matrixStorage.get(this), [1, 0, 0, -1, 0, 0])); }
  inverse() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    const det = a * d - b * c;
    if (!Number.isFinite(det) || det === 0) return new RecordingDOMMatrix([NaN, NaN, NaN, NaN, NaN, NaN]);
    return new RecordingDOMMatrix([
      d / det,
      -b / det,
      -c / det,
      a / det,
      (c * f - d * e) / det,
      (b * e - a * f) / det,
    ]);
  }
  transformPoint(point = {}) {
    const x = Number(point.x ?? 0);
    const y = Number(point.y ?? 0);
    const z = Number(point.z ?? 0);
    const w = Number(point.w ?? 1);
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return new window.DOMPoint(a * x + c * y + e * w, b * x + d * y + f * w, z, w);
  }
  toFloat32Array() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return new Float32Array([a, b, 0, 0, c, d, 0, 0, 0, 0, 1, 0, e, f, 0, 1]);
  }
  toFloat64Array() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return new Float64Array([a, b, 0, 0, c, d, 0, 0, 0, 0, 1, 0, e, f, 0, 1]);
  }
  toJSON() {
    return {
      a: this.a, b: this.b, c: this.c, d: this.d, e: this.e, f: this.f,
      m11: this.m11, m12: this.m12, m13: 0, m14: 0,
      m21: this.m21, m22: this.m22, m23: 0, m24: 0,
      m31: 0, m32: 0, m33: 1, m34: 0,
      m41: this.m41, m42: this.m42, m43: 0, m44: 1,
      is2D: true, isIdentity: this.isIdentity,
    };
  }
  toString() {
    const [a, b, c, d, e, f] = matrixStorage.get(this);
    return `matrix(${a}, ${b}, ${c}, ${d}, ${e}, ${f})`;
  }
  static fromMatrix(other) { return new RecordingDOMMatrixReadOnly(other); }
}

export class RecordingDOMMatrix extends RecordingDOMMatrixReadOnly {
  get [Symbol.toStringTag]() { return 'DOMMatrix'; }
  get a() { return super.a; }
  set a(v) { matrixStorage.get(this)[0] = Number(v); }
  get b() { return super.b; }
  set b(v) { matrixStorage.get(this)[1] = Number(v); }
  get c() { return super.c; }
  set c(v) { matrixStorage.get(this)[2] = Number(v); }
  get d() { return super.d; }
  set d(v) { matrixStorage.get(this)[3] = Number(v); }
  get e() { return super.e; }
  set e(v) { matrixStorage.get(this)[4] = Number(v); }
  get f() { return super.f; }
  set f(v) { matrixStorage.get(this)[5] = Number(v); }
  get m11() { return this.a; }
  set m11(v) { this.a = v; }
  get m12() { return this.b; }
  set m12(v) { this.b = v; }
  get m21() { return this.c; }
  set m21(v) { this.c = v; }
  get m22() { return this.d; }
  set m22(v) { this.d = v; }
  get m41() { return this.e; }
  set m41(v) { this.e = v; }
  get m42() { return this.f; }
  set m42(v) { this.f = v; }
  multiplySelf(other) { matrixStorage.set(this, multiply2D(matrixStorage.get(this), normalizeMatrix2D(other))); return this; }
  preMultiplySelf(other) { matrixStorage.set(this, multiply2D(normalizeMatrix2D(other), matrixStorage.get(this))); return this; }
  translateSelf(tx = 0, ty = 0) { matrixStorage.set(this, multiply2D(matrixStorage.get(this), [1, 0, 0, 1, Number(tx) || 0, Number(ty) || 0])); return this; }
  scaleSelf(sx = 1, sy = sx) { matrixStorage.set(this, multiply2D(matrixStorage.get(this), [Number(sx), 0, 0, Number(sy), 0, 0])); return this; }
  rotateSelf(rotZ = 0) {
    const rad = (Number(rotZ) * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    matrixStorage.set(this, multiply2D(matrixStorage.get(this), [cos, sin, -sin, cos, 0, 0]));
    return this;
  }
  invertSelf() { matrixStorage.set(this, matrixStorage.get(this.inverse())); return this; }
  static fromMatrix(other) { return new RecordingDOMMatrix(other); }
}

// SVG factories create detached values. They require no layout and share
// the same affine arithmetic as canvas transforms.
class RecordingDOMPointReadOnly {
  constructor(x = 0, y = 0, z = 0, w = 1) {
    pointStorage.set(this, [Number(x), Number(y), Number(z), Number(w)]);
  }
  static fromPoint(point = {}) { return new this(point.x, point.y, point.z, point.w); }
  get [Symbol.toStringTag]() { return 'DOMPointReadOnly'; }
  get x() { return pointStorage.get(this)[0]; }
  get y() { return pointStorage.get(this)[1]; }
  get z() { return pointStorage.get(this)[2]; }
  get w() { return pointStorage.get(this)[3]; }
  matrixTransform(matrix = {}) { return window.DOMMatrix.fromMatrix(matrix).transformPoint(this); }
  toJSON() { return { x: this.x, y: this.y, z: this.z, w: this.w }; }
}
const pointStorage = new WeakMap();
class RecordingDOMPoint extends RecordingDOMPointReadOnly {
  get [Symbol.toStringTag]() { return 'DOMPoint'; }
  get x() { return super.x; }
  set x(value) { pointStorage.get(this)[0] = Number(value); }
  get y() { return super.y; }
  set y(value) { pointStorage.get(this)[1] = Number(value); }
  get z() { return super.z; }
  set z(value) { pointStorage.get(this)[2] = Number(value); }
  get w() { return super.w; }
  set w(value) { pointStorage.get(this)[3] = Number(value); }
}
export function installGeometryInterfaces() {
  if (!window.DOMMatrixReadOnly) define('DOMMatrixReadOnly', RecordingDOMMatrixReadOnly);
  if (!window.DOMMatrix) define('DOMMatrix', RecordingDOMMatrix);
  // Its legacy window alias (Geometry Interfaces §6).
  if (!window.WebKitCSSMatrix) define('WebKitCSSMatrix', window.DOMMatrix);
  if (!window.DOMPointReadOnly) define('DOMPointReadOnly', RecordingDOMPointReadOnly);
  if (!window.DOMPoint) define('DOMPoint', RecordingDOMPoint);
  const svgRoot = window.SVGSVGElement?.prototype;
  if (svgRoot && !svgRoot.createSVGMatrix) {
    svgRoot.createSVGMatrix = function createSVGMatrix() { return new window.DOMMatrix(); };
  }
  if (svgRoot && !svgRoot.createSVGPoint) {
    svgRoot.createSVGPoint = function createSVGPoint() { return new window.DOMPoint(); };
  }
}
