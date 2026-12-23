import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { evaluateInDocument, renderOnServer, runWorker } from './test-support/run-worker.mjs';

// In a process of its own: seeding replaces the random sources of the whole process.
function seeded(body) {
  const run = spawnSync(process.execPath, ['--no-warnings', '--input-type=module', '-e', `
    import crypto from 'node:crypto';
    import { promisify } from 'node:util';
    const original = { verify: crypto.webcrypto.subtle.verify.bind(crypto.webcrypto.subtle) };
    import { seedHostRandomness } from ${JSON.stringify(new URL('./host-randomness.mjs', import.meta.url).href)};
    const unseeded = [];
    seedHostRandomness(7, (name) => unseeded.push(name));
    const { subtle } = crypto.webcrypto;
    const data = Buffer.from('message');
    const hex = (bytes) => Buffer.from(bytes).toString('hex');
    console.log(JSON.stringify(await (async () => { ${body} })()));`], { encoding: 'utf8' });
  assert.equal(run.status, 0, run.stderr);
  return JSON.parse(run.stdout);
}
function sameOnEachRun(body) {
  const first = seeded(body);
  assert.deepEqual(seeded(body), first);
  return first;
}

test('key pairs and signatures of WebCrypto are valid and the same on each run', () => {
  const { valid, unseeded } = sameOnEachRun(`
    const rsa = { modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' };
    const cases = [
      ['Ed25519'],
      ...['P-256', 'P-384', 'P-521'].map((namedCurve) => [{ name: 'ECDSA', namedCurve }, { name: 'ECDSA', hash: 'SHA-512' }]),
      [{ name: 'RSA-PSS', ...rsa }, { name: 'RSA-PSS', saltLength: 32 }],
      // The block of this length does not fill the first byte of the modulus.
      [{ name: 'RSA-PSS', ...rsa, modulusLength: 1032 }, { name: 'RSA-PSS', saltLength: 20 }],
      [{ name: 'RSASSA-PKCS1-v1_5', ...rsa }],
    ];
    const valid = [];
    const values = [];
    for (const [algorithm, parameters = algorithm] of cases) {
      const { publicKey, privateKey } = await subtle.generateKey(algorithm, false, ['sign', 'verify']);
      const signature = await subtle.sign(parameters, privateKey, data);
      valid.push(await original.verify(parameters, publicKey, signature, data) && !privateKey.extractable);
      if (algorithm.modulusLength !== 1032) values.push(hex(await subtle.exportKey('spki', publicKey)), hex(signature));
    }
    return { valid, values, unseeded };`);
  assert.deepEqual(valid, valid.map(() => true));
  // A prime of 516 bits is left to OpenSSL, and noted.
  assert.deepEqual(unseeded, ['RSA-PSS generateKey']);
});

test('encryption with a public key and shared secrets are the same on each run', () => {
  const { opened, agreed } = sameOnEachRun(`
    const rsa = await subtle.generateKey(
      { name: 'RSA-OAEP', modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-1' },
      true, ['encrypt', 'decrypt', 'wrapKey', 'unwrapKey']);
    const parameters = { name: 'RSA-OAEP', label: Buffer.from('label') };
    const message = await subtle.encrypt(parameters, rsa.publicKey, data);
    const secret = await subtle.generateKey({ name: 'AES-GCM', length: 128 }, true, ['encrypt']);
    const wrapped = await subtle.wrapKey('raw', secret, rsa.publicKey, 'RSA-OAEP').catch(() =>
      subtle.wrapKey('raw', secret, rsa.publicKey, { name: 'RSA-OAEP' }));
    const unwrapped = await subtle.unwrapKey('raw', wrapped, rsa.privateKey, { name: 'RSA-OAEP' }, 'AES-GCM', true, ['encrypt']);
    const agreed = [];
    for (const algorithm of [{ name: 'X25519' }, { name: 'ECDH', namedCurve: 'P-256' }]) {
      const [one, other] = [await subtle.generateKey(algorithm, true, ['deriveBits']), await subtle.generateKey(algorithm, true, ['deriveBits'])];
      const derive = (mine, theirs) => subtle.deriveBits({ name: algorithm.name, public: theirs.publicKey }, mine.privateKey, 256);
      agreed.push([hex(await derive(one, other)), hex(await derive(other, one))]);
    }
    return { agreed, message: hex(message), wrapped: hex(wrapped), opened: [
      hex(await subtle.decrypt(parameters, rsa.privateKey, message)) === hex(data),
      hex(await subtle.exportKey('raw', unwrapped)) === hex(await subtle.exportKey('raw', secret)),
    ] };`);
  assert.deepEqual(opened, [true, true]);
  for (const [one, other] of agreed) assert.equal(one, other);
});

test('operations that run at the same time do not exchange their values', () => {
  sameOnEachRun(`
    const algorithms = Array.from({ length: 40 }, (_, index) => (index % 2
      ? [{ name: 'AES-GCM', length: 256 }, ['encrypt'], 'raw'] : [{ name: 'ECDSA', namedCurve: 'P-256' }, ['sign', 'verify'], 'spki']));
    return Promise.all(algorithms.map(async ([algorithm, usages, format]) => {
      const key = await subtle.generateKey(algorithm, true, usages);
      return hex(await subtle.exportKey(format, key.publicKey ?? key));
    }));`);
});

test('the keys of node:crypto are the same on each run, and random results are noted', () => {
  const { valid, unseeded } = sameOnEachRun(`
    const encodings = { publicKeyEncoding: { type: 'spki', format: 'pem' }, privateKeyEncoding: { type: 'pkcs8', format: 'pem' } };
    const pem = crypto.generateKeyPairSync('ec', { namedCurve: 'prime256v1', ...encodings });
    const later = await promisify(crypto.generateKeyPair)('ed25519');
    const rsa = crypto.generateKeyPairSync('rsa', { modulusLength: 2048 });
    const secrets = [crypto.generateKeySync('aes', { length: 128 }), await promisify(crypto.generateKey)('hmac', { length: 100 })];
    const valid = [
      crypto.verify('sha256', data, pem.publicKey, crypto.sign('sha256', data, pem.privateKey)),
      crypto.verify(null, data, later.publicKey, crypto.sign(null, data, later.privateKey)),
      crypto.createVerify('sha256').update(data).verify(rsa.publicKey, crypto.createSign('sha256').update(data).sign(rsa.privateKey)),
      crypto.privateDecrypt(rsa.privateKey, crypto.publicEncrypt(rsa.publicKey, data)).equals(data),
    ];
    crypto.createECDH('prime256v1').generateKeys();
    return { valid, unseeded, pem, secrets: secrets.map((key) => key.export().toString('hex')),
      keys: [later, rsa].map(({ publicKey }) => publicKey.export({ type: 'spki', format: 'pem' })) };`);
  assert.deepEqual(valid, [true, true, true, true]);
  assert.deepEqual(unseeded, ['sign', 'publicEncrypt', 'generateKeys']);
});

test('the checks and errors of WebCrypto stay', () => {
  assert.deepEqual(seeded(`
    const error = (promise) => promise.then(() => null, ({ name }) => name);
    const { publicKey, privateKey } = await subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
    return Promise.all([
      error(subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [])),
      error(subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, publicKey, data)),
      error(subtle.sign('Ed25519', privateKey, data)),
    ]);`), ['SyntaxError', 'InvalidAccessError', 'InvalidAccessError']);
});

const signing = `
  const { publicKey, privateKey } = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
  const signature = await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, privateKey, new TextEncoder().encode('a'));
  const text = [await crypto.subtle.exportKey('jwk', publicKey), Array.from(new Uint8Array(signature))];`;

test('a document and a server entry sign with the same values on each run', () => {
  const inDocument = () => evaluateInDocument(`${signing} return text;`);
  assert.deepEqual(inDocument(), inDocument());
  const onServer = () => renderOnServer(`exports.handler = async (_, res) => { ${signing} res.end(JSON.stringify(text)); };`);
  const report = onServer();
  assert.equal(report.error, undefined);
  assert.equal(onServer().html, report.html);
  assert.ok(!('unseeded' in report.diagnostics));
});

test('the report names what stays random', () => {
  const generate = "crypto.subtle.generateKey({ name: 'RSA-PSS', modulusLength: 1032, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign'])";
  const { determinism } = runWorker(`<!doctype html><body><script>${generate};</script></body>`);
  assert.deepEqual(determinism.unseeded, ['RSA-PSS generateKey']);
  assert.ok(!('unseeded' in runWorker('<!doctype html><body></body>').determinism));
  const report = renderOnServer(`
    const { createECDH } = require('node:crypto');
    exports.handler = (_, res) => res.end(createECDH('prime256v1').generateKeys('hex').slice(0, 2));`);
  assert.deepEqual([report.html, report.diagnostics.unseeded], ['04', ['generateKeys']]);
});
