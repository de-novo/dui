// The operations of WebCrypto that draw random values, with these values from a seeded source.
import { curves, seededPrivateKey, seededSource } from './seeded-keys.mjs';
import { ecdsaSignature, oaepMessage, pssSignature } from './seeded-signatures.mjs';

const copyOf = (source) => Buffer.from(ArrayBuffer.isView(source)
  ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength) : new Uint8Array(source));
const arrayBuffer = (bytes) => new Uint8Array(bytes).buffer;
const hashName = ({ hash }) => (typeof hash === 'string' ? hash : hash.name);
const oaepOptions = ({ label }) => ({ label: label && copyOf(label) });
// The keys of these algorithms are made from a seed (FIPS 203 §7.1, FIPS 204 §5.1).
const seedBytes = (name) => (name.startsWith('ML-DSA-') ? 32 : name.startsWith('ML-KEM-') ? 64 : 0);

/**
 * The members that replace those of `subtle`. Each first runs the native one, so that its checks
 * and errors stay. `noteUnseeded` receives the name of every operation whose result stays random.
 */
export function seededSubtle(subtle, nextUint32, noteUnseeded) {
  const native = Object.fromEntries([
    'generateKey', 'importKey', 'exportKey', 'getPublicKey', 'sign', 'encrypt', 'wrapKey', 'encapsulateBits', 'encapsulateKey',
  ].filter((name) => typeof subtle[name] === 'function').map((name) => [name, subtle[name].bind(subtle)]));

  // A symmetric key is random bytes; importing seeded ones gives the same kind of key.
  function secretKey(draw, { algorithm, extractable, usages }) {
    // Only ChaCha20-Poly1305 names no length; its keys have 256 bits.
    const length = algorithm.length ?? 256;
    const format = /^(?:AES-(?!OCB)|HMAC$)/.test(algorithm.name) ? 'raw' : 'raw-secret';
    return native.importKey(format, draw(Math.ceil(length / 8)), { ...algorithm, length }, extractable, usages);
  }
  async function keyPair(draw, pair) {
    const { publicKey, privateKey } = pair;
    const { algorithm } = privateKey;
    if (seedBytes(algorithm.name)) {
      const seeded = await native.importKey('raw-seed', draw(seedBytes(algorithm.name)), algorithm, privateKey.extractable, privateKey.usages);
      return { publicKey: await native.getPublicKey(seeded, publicKey.usages), privateKey: seeded };
    }
    const jwk = seededPrivateKey(draw, algorithm);
    if (!jwk) {
      noteUnseeded(`${algorithm.name} generateKey`);
      return pair;
    }
    const { kty, crv, n, e, x, y } = jwk;
    return {
      publicKey: await native.importKey('jwk', { kty, crv, n, e, x, y }, algorithm, publicKey.extractable, publicKey.usages),
      privateKey: await native.importKey('jwk', jwk, algorithm, privateKey.extractable, privateKey.usages),
    };
  }
  const members = {
    async generateKey(...args) {
      const draw = seededSource(nextUint32);
      const generated = await native.generateKey(...args);
      return generated.type === 'secret' ? secretKey(draw, generated) : keyPair(draw, generated);
    },
    async sign(parameters, key, data) {
      const draw = seededSource(nextUint32);
      const signature = await native.sign(parameters, key, data);
      const { name, namedCurve } = key.algorithm;
      if (name === 'ECDSA' && Object.hasOwn(curves, namedCurve)) return arrayBuffer(ecdsaSignature(draw, { hash: hashName(parameters) }, key, copyOf(data)));
      if (name === 'RSA-PSS' && parameters.saltLength > 0) return arrayBuffer(pssSignature(draw, parameters, key, copyOf(data)));
      if (!/^(?:HMAC|KMAC|RSA|Ed)/.test(name)) noteUnseeded(`${name} sign`);
      return signature;
    },
    async encrypt(parameters, key, data) {
      const draw = seededSource(nextUint32);
      const message = await native.encrypt(parameters, key, data);
      return key.algorithm.name === 'RSA-OAEP' ? arrayBuffer(oaepMessage(draw, oaepOptions(parameters), key, copyOf(data))) : message;
    },
    async wrapKey(format, key, wrappingKey, parameters) {
      const draw = seededSource(nextUint32);
      const wrapped = await native.wrapKey(format, key, wrappingKey, parameters);
      if (wrappingKey.algorithm.name !== 'RSA-OAEP') return wrapped;
      const exported = await native.exportKey(format, key);
      const bytes = format === 'jwk' ? Buffer.from(JSON.stringify(exported)) : copyOf(exported);
      return arrayBuffer(oaepMessage(draw, oaepOptions(parameters), wrappingKey, bytes));
    },
  };
  for (const name of ['encapsulateBits', 'encapsulateKey']) {
    members[name] = async (...args) => {
      const result = await native[name](...args);
      noteUnseeded(`${args[1].algorithm.name} ${name}`);
      return result;
    };
  }
  return members;
}
