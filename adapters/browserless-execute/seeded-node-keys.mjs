// The keys of `node:crypto` from a seeded source, for a server entry. What its asymmetric
// signatures and encryption draw inside OpenSSL stays random and is noted.
import crypto from 'node:crypto';
import { promisify } from 'node:util';
import { codes, jwkOf, keyRule } from './seeded-keys.mjs';

const { KeyObject, constants, createPrivateKey, createPublicKey, createSecretKey } = crypto;
const replaced = [
  'generateKeyPairSync', 'generateKeyPair', 'generateKeySync', 'generateKey',
  'sign', 'publicEncrypt', 'generatePrime', 'generatePrimeSync', 'encapsulate',
];

// Whether a signature with this key and these options has no random part.
function signsWithoutRandomness(options) {
  const given = [options, options.key].find((value) => value instanceof KeyObject || value instanceof CryptoKey);
  const key = given instanceof CryptoKey ? KeyObject.from(given) : given ?? createPrivateKey(options);
  return keyRule(codes.NODE_SIGN, { option: options.padding ?? NaN }, key.asymmetricKeyType).code === codes.KEEP;
}

/** The members that replace those of `node:crypto`; each first runs the native one. */
export function seededNodeKeys(nextUint32, noteUnseeded) {
  const native = Object.fromEntries(replaced.map((name) => [name, crypto[name]]));
  function keyPair(seed, type, options, generated) {
    const { modulusLength, publicExponent, namedCurve = '' } = options ?? {};
    const { code, bytes } = keyRule(codes.NODE_KEY, { seed, size: modulusLength, option: publicExponent }, type, namedCurve);
    if (code === codes.NOTE) {
      noteUnseeded(`${type} generateKeyPair`);
      return generated;
    }
    const privateKey = createPrivateKey(code === codes.JWK
      ? { key: jwkOf(bytes), format: 'jwk' } : { key: Buffer.from(bytes), format: 'der', type: 'pkcs8' });
    const publicKey = createPublicKey(privateKey);
    return {
      publicKey: options?.publicKeyEncoding ? publicKey.export(options.publicKeyEncoding) : publicKey,
      privateKey: options?.privateKeyEncoding ? privateKey.export(options.privateKeyEncoding) : privateKey,
    };
  }
  const secretKey = (seed, { length }) => createSecretKey(keyRule(codes.NODE_SECRET, { seed, size: length }).bytes);
  const noting = (name, isSeeded = () => false) => (...args) => {
    const result = native[name](...args);
    if (!isSeeded(...args)) noteUnseeded(name);
    return result;
  };
  const members = {
    generateKeyPairSync(type, options) {
      return keyPair(nextUint32(), type, options, native.generateKeyPairSync(type, options));
    },
    generateKeyPair(type, options, callback) {
      const [settings, done] = typeof options === 'function' ? [undefined, options] : [options, callback];
      const seed = nextUint32();
      native.generateKeyPair(type, settings, typeof done !== 'function' ? done : (error, publicKey, privateKey) => {
        if (error) return done(error);
        const pair = keyPair(seed, type, settings, { publicKey, privateKey });
        return done(null, pair.publicKey, pair.privateKey);
      });
    },
    generateKeySync(type, options) {
      native.generateKeySync(type, options);
      return secretKey(nextUint32(), options);
    },
    generateKey(type, options, callback) {
      const seed = nextUint32();
      native.generateKey(type, options, typeof callback !== 'function' ? callback
        : (error) => (error ? callback(error) : callback(null, secretKey(seed, options))));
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
