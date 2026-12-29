//! Keys, signatures and secrets that an application draws are the same on each run.
use super::{attribute, html, render_on_server, run};
use serde_json::{Value, json};

/// What `body` returns in a server entry, and the operations that stayed random there. The worker
/// seeds the random sources of its whole process before it loads the entry.
#[track_caller]
fn seeded(body: &str) -> (Value, Option<Value>) {
    let report = render_on_server(&format!(
        "const crypto = require('node:crypto');
    const {{ promisify }} = require('node:util');
    const {{ subtle }} = crypto.webcrypto;
    const data = Buffer.from('message');
    const hex = (bytes) => Buffer.from(bytes).toString('hex');
    exports.handler = async (_, res) => {{
      res.end(JSON.stringify(await (async () => {{ {body} }})()));
    }};"
    ));
    assert_eq!(report.get("error"), None, "{report}");
    let value = serde_json::from_str(html(&report)).expect("JSON of the entry");
    (value, report["diagnostics"].get("unseeded").cloned())
}

#[track_caller]
fn same_on_each_run(body: &str) -> (Value, Option<Value>) {
    let first = seeded(body);
    assert_eq!(seeded(body), first);
    first
}

#[test]
fn key_pairs_and_signatures_of_webcrypto_are_valid_and_the_same_on_each_run() {
    // Nothing replaces `verify`: it is the one of the platform.
    let (result, unseeded) = same_on_each_run(
        r#"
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
      valid.push(await subtle.verify(parameters, publicKey, signature, data) && !privateKey.extractable);
      if (algorithm.modulusLength !== 1032) values.push(hex(await subtle.exportKey('spki', publicKey)), hex(signature));
    }
    return { valid, values };"#,
    );
    assert_eq!(result["valid"], json!(vec![true; 7]));
    // A prime of 516 bits is left to OpenSSL, and noted.
    assert_eq!(unseeded, Some(json!(["RSA-PSS generateKey"])));
}

#[test]
fn keys_signatures_and_messages_keep_the_bytes_of_the_first_implementation() {
    // Recorded from the JavaScript that these rules replaced. A change gives every application
    // other keys, and with them other pages.
    let (digests, unseeded) = seeded(
        r#"
    const rsa = (name, hash) => ({ name, hash, modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]) });
    const values = [];
    const key = async (algorithm, usages) => {
      const pair = await subtle.generateKey(algorithm, true, usages);
      values.push(await subtle.exportKey('pkcs8', pair.privateKey));
      return pair;
    };
    for (const namedCurve of ['P-256', 'P-384', 'P-521']) {
      const { privateKey } = await key({ name: 'ECDSA', namedCurve }, ['sign', 'verify']);
      values.push(await subtle.sign({ name: 'ECDSA', hash: 'SHA-384' }, privateKey, data));
    }
    const { privateKey } = await key(rsa('RSA-PSS', 'SHA-256'), ['sign', 'verify']);
    values.push(await subtle.sign({ name: 'RSA-PSS', saltLength: 20 }, privateKey, data));
    const { publicKey } = await key(rsa('RSA-OAEP', 'SHA-512'), ['encrypt', 'decrypt']);
    values.push(await subtle.encrypt({ name: 'RSA-OAEP', label: Buffer.from('label') }, publicKey, data));
    for (const name of ['Ed448', 'X25519']) await key(name, name === 'Ed448' ? ['sign', 'verify'] : ['deriveBits']);
    values.push(crypto.generateKeyPairSync('x448').privateKey.export({ type: 'pkcs8', format: 'der' }));
    values.push(crypto.generateKeySync('hmac', { length: 100 }).export());
    return values.map((value) => crypto.createHash('sha256').update(Buffer.from(value)).digest('hex').slice(0, 16));"#,
    );
    assert_eq!(
        digests,
        json!([
            "535d257870e89c24",
            "9b3f61659574cd3c",
            "ffcb9b9f917db888",
            "054a336e2d4ddd59",
            "8d7dafcea140bf89",
            "e0ea4a14836e49fe",
            "c3bcea1633fec4e7",
            "6be47322621257dc",
            "35013ec2eced3cf8",
            "1bd02e3dd21d5340",
            "44341f5dadc3cb61",
            "cb92f462676f2042",
            "5121c5480ebadbdc",
            "d09ff436236898a4"
        ])
    );
    assert_eq!(unseeded, None);
}

#[test]
fn encryption_with_a_public_key_and_shared_secrets_are_the_same_on_each_run() {
    let (result, _) = same_on_each_run(
        r#"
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
    ] };"#,
    );
    assert_eq!(result["opened"], json!([true, true]));
    let agreed = result["agreed"].as_array().expect("secrets");
    assert_eq!(agreed.len(), 2);
    for pair in agreed {
        assert_eq!(pair[0], pair[1]);
    }
}

#[test]
fn operations_that_run_at_the_same_time_do_not_exchange_their_values() {
    let (keys, _) = same_on_each_run(
        r#"
    const algorithms = Array.from({ length: 40 }, (_, index) => (index % 2
      ? [{ name: 'AES-GCM', length: 256 }, ['encrypt'], 'raw'] : [{ name: 'ECDSA', namedCurve: 'P-256' }, ['sign', 'verify'], 'spki']));
    return Promise.all(algorithms.map(async ([algorithm, usages, format]) => {
      const key = await subtle.generateKey(algorithm, true, usages);
      return hex(await subtle.exportKey(format, key.publicKey ?? key));
    }));"#,
    );
    assert_eq!(keys.as_array().map(Vec::len), Some(40));
}

#[test]
fn keys_of_node_crypto_are_the_same_on_each_run_and_random_results_are_noted() {
    let (result, unseeded) = same_on_each_run(
        r#"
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
    return { valid, pem, secrets: secrets.map((key) => key.export().toString('hex')),
      keys: [later, rsa].map(({ publicKey }) => publicKey.export({ type: 'spki', format: 'pem' })) };"#,
    );
    assert_eq!(result["valid"], json!([true, true, true, true]));
    // The report sorts the names.
    assert_eq!(
        unseeded,
        Some(json!(["generateKeys", "publicEncrypt", "sign"]))
    );
}

#[test]
fn checks_and_errors_of_webcrypto_stay() {
    let (errors, _) = seeded(
        r#"
    const error = (promise) => promise.then(() => null, ({ name }) => name);
    const { publicKey, privateKey } = await subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
    return Promise.all([
      error(subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [])),
      error(subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, publicKey, data)),
      error(subtle.sign('Ed25519', privateKey, data)),
    ]);"#,
    );
    assert_eq!(
        errors,
        json!(["SyntaxError", "InvalidAccessError", "InvalidAccessError"])
    );
}

const SIGNING: &str = r#"
  const { publicKey, privateKey } = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
  const signature = await crypto.subtle.sign({ name: 'ECDSA', hash: 'SHA-256' }, privateKey, new TextEncoder().encode('a'));
  const text = [await crypto.subtle.exportKey('jwk', publicKey), Array.from(new Uint8Array(signature))];"#;

#[test]
fn document_and_server_entry_sign_with_the_same_values_on_each_run() {
    let page = format!(
        "<!doctype html><html><body><script>
    (async () => {{ {SIGNING} return text; }})().then(
      (value) => document.body.setAttribute('data-result', JSON.stringify({{ value }})),
      (error) => document.body.setAttribute('data-result', JSON.stringify({{ error: String(error) }})),
    );
  </script></body></html>"
    );
    let in_document = || {
        let report = run(&page, json!({}));
        let result = attribute(&report, "data-result").expect("result of the page");
        assert_eq!(result.get("error"), None);
        result["value"].clone()
    };
    let signed = in_document();
    assert!(signed.is_array(), "{signed}");
    assert_eq!(in_document(), signed);
    let entry = format!(
        "exports.handler = async (_, res) => {{ {SIGNING} res.end(JSON.stringify(text)); }};"
    );
    let report = render_on_server(&entry);
    assert_eq!(report.get("error"), None);
    assert_eq!(html(&render_on_server(&entry)), html(&report));
    assert_eq!(report["diagnostics"].get("unseeded"), None);
}

#[test]
fn report_names_what_stays_random() {
    let generate = "crypto.subtle.generateKey({ name: 'RSA-PSS', modulusLength: 1032, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' }, true, ['sign'])";
    let report = run(
        &format!("<!doctype html><body><script>{generate};</script></body>"),
        json!({}),
    );
    assert_eq!(
        report["determinism"]["unseeded"],
        json!(["RSA-PSS generateKey"])
    );
    let empty = run("<!doctype html><body></body>", json!({}));
    assert!(empty["determinism"].is_object());
    assert_eq!(empty["determinism"].get("unseeded"), None);
    let report = render_on_server(
        "const { createECDH } = require('node:crypto');
    exports.handler = (_, res) => res.end(createECDH('prime256v1').generateKeys('hex').slice(0, 2));",
    );
    assert_eq!(html(&report), "04");
    assert_eq!(report["diagnostics"]["unseeded"], json!(["generateKeys"]));
}
