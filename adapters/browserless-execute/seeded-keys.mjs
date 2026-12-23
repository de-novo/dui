// Private keys from seeded random bytes. OpenSSL draws its own and offers no way to give them.
// The keys are ordinary ones: every implementation accepts them.
import crypto from 'node:crypto';
import { createSeededPrng, fillSeededBytes } from './determinism.mjs';

export const curves = {
  'P-256': { name: 'prime256v1', bytes: 32, order: 0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551n },
  'P-384': { name: 'secp384r1', bytes: 48, order: 0xffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973n },
  'P-521': { name: 'secp521r1', bytes: 66, order: 0x01fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffa51868783bf2f966b7fcc0148f709a5d03bb5c9b8899c47aebb6fb71e91386409n },
};
// The PKCS #8 form of these keys is a fixed head and the random bytes (RFC 8410 §7).
const octetKeys = {
  Ed25519: { head: '302e020100300506032b657004220420', bytes: 32 },
  X25519: { head: '302e020100300506032b656e04220420', bytes: 32 },
  Ed448: { head: '3047020100300506032b6571043b0439', bytes: 57 },
  X448: { head: '3046020100300506032b656f043a0438', bytes: 56 },
};

export const toInteger = (bytes) => BigInt(`0x${Buffer.from(bytes).toString('hex') || '0'}`);
export const toBytes = (integer, length) => Buffer.from(integer.toString(16).padStart(length * 2, '0'), 'hex');
const toBase64 = (integer, length = Math.ceil(integer.toString(16).length / 2)) => toBytes(integer, length).toString('base64url');
export const modulo = (value, modulus) => ((value % modulus) + modulus) % modulus;
export function inverse(value, modulus) {
  let [previous, current, previousFactor, factor] = [modulus, modulo(value, modulus), 0n, 1n];
  while (current !== 0n) {
    const quotient = previous / current;
    [previous, current] = [current, previous - quotient * current];
    [previousFactor, factor] = [factor, previousFactor - quotient * factor];
  }
  return modulo(previousFactor, modulus);
}

const smallPrimes = [];
for (let candidate = 3; candidate < 4_000; candidate += 2) {
  if (smallPrimes.every((prime) => candidate % prime !== 0)) smallPrimes.push(candidate);
}
// The first prime from a random start that RSA can use with this public exponent.
function primeFrom(draw, bits, exponent) {
  const start = draw(Math.ceil(bits / 8));
  // Two high bits, so that the product of two primes has its full length.
  start[0] |= 0xc0;
  start[start.length - 1] |= 1;
  const first = toInteger(start);
  const remainders = smallPrimes.map((prime) => Number(first % BigInt(prime)));
  for (let offset = 0; ; offset += 2) {
    if (smallPrimes.some((prime, index) => (remainders[index] + offset) % prime === 0)) continue;
    const candidate = first + BigInt(offset);
    if ((candidate - 1n) % exponent !== 0n && crypto.checkPrimeSync(candidate)) return candidate;
  }
}

function rsaKey(draw, { modulusLength, publicExponent }) {
  const e = toInteger(publicExponent);
  const p = primeFrom(draw, modulusLength / 2, e);
  const q = primeFrom(draw, modulusLength / 2, e);
  const d = inverse(e, (p - 1n) * (q - 1n));
  const [n, dp, dq, qi] = [p * q, d % (p - 1n), d % (q - 1n), inverse(q, p)];
  return { kty: 'RSA', ...Object.fromEntries(Object.entries({ n, e, d, p, q, dp, dq, qi }).map(([name, value]) => [name, toBase64(value)])) };
}
export function scalar(draw, { bytes, order }) {
  // Eight bytes more than the order has make the remainder uniform enough (FIPS 186-5 §A.2.1).
  return modulo(toInteger(draw(bytes + 8)), order - 1n) + 1n;
}
export function pointOf(curve, factor) {
  const key = crypto.createECDH(curve.name);
  key.setPrivateKey(toBytes(factor, curve.bytes));
  const point = key.getPublicKey();
  return { x: point.subarray(1, 1 + curve.bytes), y: point.subarray(1 + curve.bytes) };
}
function ellipticKey(draw, { namedCurve }) {
  const curve = curves[namedCurve];
  const d = scalar(draw, curve);
  const { x, y } = pointOf(curve, d);
  return { kty: 'EC', crv: namedCurve, d: toBase64(d, curve.bytes), x: x.toString('base64url'), y: y.toString('base64url') };
}
function octetKey(draw, { name }) {
  const { head, bytes } = octetKeys[name];
  const key = Buffer.concat([Buffer.from(head, 'hex'), draw(bytes)]);
  return crypto.createPrivateKey({ key, format: 'der', type: 'pkcs8' }).export({ format: 'jwk' });
}

/**
 * A source of random bytes of its own, which one operation takes when it is called. Operations
 * run on threads and end in any order; the values each one draws must not depend on that.
 */
export function seededSource(nextUint32) {
  const own = createSeededPrng(nextUint32());
  return (size) => fillSeededBytes(Buffer.alloc(size), own.nextUint32);
}
/** The private key that replaces a generated one, as a JWK; undefined for other algorithms. */
export function seededPrivateKey(draw, algorithm) {
  // Lengths that are no whole number of bytes for each prime are left to OpenSSL.
  if (algorithm.name.startsWith('RSA')) return algorithm.modulusLength % 16 === 0 ? rsaKey(draw, algorithm) : undefined;
  if (Object.hasOwn(curves, algorithm.namedCurve ?? '')) return ellipticKey(draw, algorithm);
  return Object.hasOwn(octetKeys, algorithm.name) ? octetKey(draw, algorithm) : undefined;
}
