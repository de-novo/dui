// Signatures and encryption whose random parts come from a seeded source. OpenSSL draws them
// itself. The values are ordinary ones: every implementation verifies and decrypts them.
import crypto from 'node:crypto';
import { curves, inverse, modulo, pointOf, scalar, toBytes, toInteger } from './seeded-keys.mjs';

const { KeyObject, constants, createHash } = crypto;

const nodeHash = (name) => name.replace(/^SHA-/i, 'sha').toLowerCase();
const digest = (hash, ...parts) => parts.reduce((state, part) => state.update(part), createHash(hash)).digest();
// The mask of RFC 8017 §B.2.1, applied to `bytes`.
function masked(hash, seed, bytes) {
  const result = Buffer.from(bytes);
  const counter = Buffer.alloc(4);
  for (let offset = 0, block; offset < result.length; offset += block.length) {
    block = digest(hash, seed, counter);
    counter.writeUInt32BE(counter.readUInt32BE() + 1);
    for (let index = 0; index < block.length && offset + index < result.length; index += 1) result[offset + index] ^= block[index];
  }
  return result;
}

// ECDSA (FIPS 186-5 §6.4.1).
export function ecdsaSignature(draw, { hash }, key, data) {
  const curve = curves[key.algorithm.namedCurve];
  const d = toInteger(Buffer.from(KeyObject.from(key).export({ format: 'jwk' }).d, 'base64url'));
  const hashed = digest(nodeHash(hash), data);
  const e = toInteger(hashed.subarray(0, curve.bytes));
  for (;;) {
    const k = scalar(draw, curve);
    const r = toInteger(pointOf(curve, k).x) % curve.order;
    const s = modulo(inverse(k, curve.order) * (e + r * d), curve.order);
    if (r !== 0n && s !== 0n) return Buffer.concat([toBytes(r, curve.bytes), toBytes(s, curve.bytes)]);
  }
}
// RSASSA-PSS (RFC 8017 §9.1.1).
export function pssSignature(draw, { saltLength }, key, data) {
  const hash = nodeHash(key.algorithm.hash.name);
  const bits = key.algorithm.modulusLength - 1;
  const salt = draw(saltLength);
  const hashed = digest(hash, Buffer.alloc(8), digest(hash, data), salt);
  const block = Buffer.alloc(Math.ceil(bits / 8) - hashed.length - 1);
  block[block.length - salt.length - 1] = 1;
  salt.copy(block, block.length - salt.length);
  const maskedBlock = masked(hash, hashed, block);
  maskedBlock[0] &= 0xff >> (Math.ceil(bits / 8) * 8 - bits);
  // A modulus of one bit more than whole bytes has a byte that the block does not fill.
  const head = Buffer.alloc(Math.ceil(key.algorithm.modulusLength / 8) - Math.ceil(bits / 8));
  return crypto.privateEncrypt(
    { key: KeyObject.from(key), padding: constants.RSA_NO_PADDING },
    Buffer.concat([head, maskedBlock, hashed, Buffer.from([0xbc])]),
  );
}
// RSAES-OAEP (RFC 8017 §7.1.1).
export function oaepMessage(draw, { label = Buffer.alloc(0) }, key, data) {
  const hash = nodeHash(key.algorithm.hash.name);
  const labelHash = digest(hash, label);
  const block = Buffer.alloc(Math.ceil(key.algorithm.modulusLength / 8) - labelHash.length - 1);
  labelHash.copy(block);
  block[block.length - data.length - 1] = 1;
  data.copy(block, block.length - data.length);
  const seed = draw(labelHash.length);
  const maskedBlock = masked(hash, seed, block);
  return crypto.publicEncrypt(
    { key: KeyObject.from(key), padding: constants.RSA_NO_PADDING },
    Buffer.concat([Buffer.from([0]), masked(hash, maskedBlock, seed), maskedBlock]),
  );
}
