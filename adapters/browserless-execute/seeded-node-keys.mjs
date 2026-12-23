// The keys of `node:crypto` from a seeded source, for a server entry. What its asymmetric
// signatures and encryption draw inside OpenSSL stays random and is noted.
import crypto from 'node:crypto';
import { promisify } from 'node:util';
import { seededPrivateKey, seededSource } from './seeded-keys.mjs';

const { KeyObject, constants, createPrivateKey, createPublicKey, createSecretKey } = crypto;
const replaced = [
  'generateKeyPairSync', 'generateKeyPair', 'generateKeySync', 'generateKey',
  'sign', 'publicEncrypt', 'generatePrime', 'generatePrimeSync', 'encapsulate',
];
const curveNames = { prime256v1: 'P-256', secp384r1: 'P-384', secp521r1: 'P-521' };
const octetNames = { ed25519: 'Ed25519', x25519: 'X25519', ed448: 'Ed448', x448: 'X448' };

function webAlgorithm(type, { modulusLength, publicExponent = 0x10001, namedCurve } = {}) {
  if (type === 'rsa') return { name: 'RSA', modulusLength, publicExponent: Buffer.from(publicExponent.toString(16).padStart(8, '0'), 'hex') };
  if (type === 'ec') return { name: 'EC', namedCurve: curveNames[namedCurve] ?? namedCurve };
  return { name: octetNames[type] ?? type };
}
// Whether a signature with this key and these options has no random part.
function signsWithoutRandomness(options) {
  const given = [options, options.key].find((value) => value instanceof KeyObject || value instanceof CryptoKey);
  const key = given instanceof CryptoKey ? KeyObject.from(given) : given ?? createPrivateKey(options);
  const type = key.asymmetricKeyType;
  if (type === 'rsa') return (options.padding ?? constants.RSA_PKCS1_PADDING) === constants.RSA_PKCS1_PADDING;
  return type === 'ed25519' || type === 'ed448';
}

/** The members that replace those of `node:crypto`; each first runs the native one. */
export function seededNodeKeys(nextUint32, noteUnseeded) {
  const native = Object.fromEntries(replaced.map((name) => [name, crypto[name]]));
  function keyPair(draw, type, options, generated) {
    const jwk = seededPrivateKey(draw, webAlgorithm(type, options));
    if (!jwk) {
      noteUnseeded(`${type} generateKeyPair`);
      return generated;
    }
    const privateKey = createPrivateKey({ key: jwk, format: 'jwk' });
    const publicKey = createPublicKey(privateKey);
    return {
      publicKey: options?.publicKeyEncoding ? publicKey.export(options.publicKeyEncoding) : publicKey,
      privateKey: options?.privateKeyEncoding ? privateKey.export(options.privateKeyEncoding) : privateKey,
    };
  }
  const secretKey = (draw, { length }) => createSecretKey(draw(Math.floor(length / 8)));
  const noting = (name, isSeeded = () => false) => (...args) => {
    const result = native[name](...args);
    if (!isSeeded(...args)) noteUnseeded(name);
    return result;
  };
  const members = {
    generateKeyPairSync(type, options) {
      return keyPair(seededSource(nextUint32), type, options, native.generateKeyPairSync(type, options));
    },
    generateKeyPair(type, options, callback) {
      const [settings, done] = typeof options === 'function' ? [undefined, options] : [options, callback];
      const draw = seededSource(nextUint32);
      native.generateKeyPair(type, settings, typeof done !== 'function' ? done : (error, publicKey, privateKey) => {
        if (error) return done(error);
        const pair = keyPair(draw, type, settings, { publicKey, privateKey });
        return done(null, pair.publicKey, pair.privateKey);
      });
    },
    generateKeySync(type, options) {
      native.generateKeySync(type, options);
      return secretKey(seededSource(nextUint32), options);
    },
    generateKey(type, options, callback) {
      const draw = seededSource(nextUint32);
      native.generateKey(type, options, typeof callback !== 'function' ? callback
        : (error) => (error ? callback(error) : callback(null, secretKey(draw, options))));
    },
    sign: noting('sign', (algorithm, data, key) => signsWithoutRandomness(key)),
    publicEncrypt: noting('publicEncrypt', (key) => key.padding === constants.RSA_NO_PADDING),
    generatePrime: noting('generatePrime'),
    generatePrimeSync: noting('generatePrimeSync'),
    encapsulate: noting('encapsulate'),
  };
  Object.defineProperty(members.generateKeyPair, promisify.custom, {
    value: (type, options) => new Promise((resolve, reject) => {
      members.generateKeyPair(type, options, (error, publicKey, privateKey) => (error ? reject(error) : resolve({ publicKey, privateKey })));
    }),
  });
  return members;
}
/** The methods of the objects of `node:crypto` whose results stay random. */
export function noteUnseededObjects(replace, noteUnseeded) {
  const { sign } = crypto.Sign.prototype;
  replace(crypto.Sign.prototype, {
    sign(options, encoding) {
      const signature = Reflect.apply(sign, this, [options, encoding]);
      if (!signsWithoutRandomness(options)) noteUnseeded('sign');
      return signature;
    },
  });
  for (const { prototype } of [crypto.ECDH, crypto.DiffieHellman, crypto.DiffieHellmanGroup]) {
    const { generateKeys } = prototype;
    replace(prototype, {
      generateKeys(...args) {
        noteUnseeded('generateKeys');
        return Reflect.apply(generateKeys, this, args);
      },
    });
  }
}
