// The operations of WebCrypto that draw random values, with these values from a seeded source.
import crypto from 'node:crypto';
import { codes, jwkOf, keyRule } from './seeded-keys.mjs';

const { KeyObject, constants, createHash, createPrivateKey, privateEncrypt, publicEncrypt } = crypto;
const copyOf = (source) => Buffer.from(ArrayBuffer.isView(source)
  ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength) : new Uint8Array(source));
const arrayBuffer = (bytes) => new Uint8Array(bytes).buffer;
const hashName = ({ hash }) => (typeof hash === 'string' ? hash : hash.name);
const digest = (hash, data) => createHash(hash).update(copyOf(data)).digest();
// OpenSSL raises a finished block to the power of the key.
const unpadded = (key) => ({ key: KeyObject.from(key), padding: constants.RSA_NO_PADDING });

function oaepMessage(seed, { label = [] }, key, data) {
  const { modulusLength: size, hash } = key.algorithm;
  const { bytes } = keyRule(codes.OAEP, { seed, size, hash: hash.name }, copyOf(label), data);
  return arrayBuffer(publicEncrypt(unpadded(key), bytes));
}

/**
 * The members that replace those of `subtle`. Each first runs the native one, so that its checks
 * and errors stay. `noteUnseeded` receives the name of every operation whose result stays random.
 */
export function seededSubtle(subtle, nextUint32, noteUnseeded) {
  const native = Object.fromEntries([
    'generateKey', 'importKey', 'exportKey', 'getPublicKey', 'sign', 'encrypt', 'wrapKey', 'encapsulateBits', 'encapsulateKey',
  ].filter((name) => typeof subtle[name] === 'function').map((name) => [name, subtle[name].bind(subtle)]));

  function secretKey(seed, { algorithm, extractable, usages }) {
    // Only ChaCha20-Poly1305 names no length; its keys have 256 bits.
    const length = algorithm.length ?? 256;
    const { code, bytes } = keyRule(codes.WEB_SECRET, { seed, size: length }, algorithm.name);
    return native.importKey(code === codes.RAW ? 'raw' : 'raw-secret', bytes, { ...algorithm, length }, extractable, usages);
  }
  async function keyPair(seed, pair) {
    const { publicKey, privateKey } = pair;
    const { algorithm } = privateKey;
    const { name, namedCurve = '', modulusLength, publicExponent = [] } = algorithm;
    const { code, bytes } = keyRule(codes.WEB_KEY, { seed, size: modulusLength }, name, namedCurve, publicExponent);
    if (code === codes.SEED) {
      const seeded = await native.importKey('raw-seed', bytes, algorithm, privateKey.extractable, privateKey.usages);
      return { publicKey: await native.getPublicKey(seeded, publicKey.usages), privateKey: seeded };
    }
    if (code === codes.NOTE) {
      noteUnseeded(`${name} generateKey`);
      return pair;
    }
    const jwk = code === codes.JWK ? jwkOf(bytes)
      : createPrivateKey({ key: Buffer.from(bytes), format: 'der', type: 'pkcs8' }).export({ format: 'jwk' });
    const { kty, crv, n, e, x, y } = jwk;
    return {
      publicKey: await native.importKey('jwk', { kty, crv, n, e, x, y }, algorithm, publicKey.extractable, publicKey.usages),
      privateKey: await native.importKey('jwk', jwk, algorithm, privateKey.extractable, privateKey.usages),
    };
  }
  const members = {
    async generateKey(...args) {
      const seed = nextUint32();
      const generated = await native.generateKey(...args);
      return generated.type === 'secret' ? secretKey(seed, generated) : keyPair(seed, generated);
    },
    async sign(parameters, key, data) {
      const seed = nextUint32();
      const signature = await native.sign(parameters, key, data);
      const { name, namedCurve = '', modulusLength } = key.algorithm;
      const { code } = keyRule(codes.WEB_SIGN, { size: parameters.saltLength }, name, namedCurve);
      if (code === codes.USE_ECDSA) {
        const { d } = KeyObject.from(key).export({ format: 'jwk' });
        return keyRule(codes.ECDSA, { seed }, namedCurve, Buffer.from(d, 'base64url'), digest(hashName(parameters), data)).bytes.buffer;
      }
      if (code === codes.USE_PSS) {
        const hash = key.algorithm.hash.name;
        const { bytes } = keyRule(codes.PSS, { seed, size: modulusLength, option: parameters.saltLength, hash }, digest(hash, data));
        return arrayBuffer(privateEncrypt(unpadded(key), bytes));
      }
      if (code === codes.NOTE) noteUnseeded(`${name} sign`);
      return signature;
    },
    async encrypt(parameters, key, data) {
      const seed = nextUint32();
      const message = await native.encrypt(parameters, key, data);
      return key.algorithm.name === 'RSA-OAEP' ? oaepMessage(seed, parameters, key, copyOf(data)) : message;
    },
    async wrapKey(format, key, wrappingKey, parameters) {
      const seed = nextUint32();
      const wrapped = await native.wrapKey(format, key, wrappingKey, parameters);
      if (wrappingKey.algorithm.name !== 'RSA-OAEP') return wrapped;
      const exported = await native.exportKey(format, key);
      const bytes = format === 'jwk' ? Buffer.from(JSON.stringify(exported)) : copyOf(exported);
      return oaepMessage(seed, parameters, wrappingKey, bytes);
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
