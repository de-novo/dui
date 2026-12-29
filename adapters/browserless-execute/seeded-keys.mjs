// Runs the key rules of Rust. OpenSSL lives in Node, so a rule that needs one of its primitives
// asks here. The rules load with the first key: most applications make none.
import crypto from 'node:crypto';
import source from './key-rules/compiled.json' with { type: 'json' };

const { checkPrimeSync, createECDH, createHash } = crypto;
export const { codes } = source;
let rules;

function put(bytes) {
  const address = rules.dui_key_buffer(bytes.length);
  if (!address) throw new RangeError('Key buffer unavailable');
  new Uint8Array(rules.memory.buffer, address, bytes.length).set(bytes);
}
const taken = () => new Uint8Array(rules.memory.buffer, rules.dui_key_address(), rules.dui_key_length()).slice();

function answer(request, bytes, hash) {
  if (request === codes.PRIME) return [Number(checkPrimeSync(bytes))];
  if (request === codes.HASH) return createHash(hash).update(bytes).digest();
  const key = createECDH(source.points[request - codes.POINT]);
  key.setPrivateKey(bytes);
  return key.getPublicKey();
}

/**
 * The code and the bytes of one operation. `fields` are texts and bytes in the order that the
 * operation names them, `hash` is the digest that it uses.
 */
export function keyRule(operation, { seed = 0, size = NaN, option = NaN, hash }, ...fields) {
  rules ??= new WebAssembly.Instance(new WebAssembly.Module(Buffer.from(source.wasm, 'base64'))).exports;
  put(Buffer.concat(fields.flatMap((field) => {
    const bytes = Buffer.from(field);
    const length = Buffer.alloc(4);
    length.writeUInt32LE(bytes.length);
    return [length, bytes];
  })));
  let code = rules.dui_key_start(operation, seed, size, option);
  while (code >= codes.PRIME) {
    put(answer(code, taken(), hash));
    code = rules.dui_key_resume();
  }
  return { code, bytes: taken() };
}
export const jwkOf = (bytes) => JSON.parse(Buffer.from(bytes).toString());
