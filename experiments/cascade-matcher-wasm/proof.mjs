import { readFile } from "node:fs/promises";

const SENTINEL = 0x4e4d;
const names = [
  "matcher_invoked",
  "probe",
  "id_match",
  "child_match",
  "sibling_match",
  "tree_len",
  "subject_index",
];

const expect = process.argv[2];
const file = process.argv[3];
if ((expect !== "with" && expect !== "without") || !file) {
  console.error("usage: node proof.mjs with|without <wasm>");
  process.exit(2);
}

const bytes = await readFile(file);
const { instance } = await WebAssembly.instantiate(bytes, {});
for (const name of names) {
  if (typeof instance.exports[name] !== "function") {
    throw new Error(`missing export ${name}`);
  }
}

const reading = Object.fromEntries(names.map((name) => [name, instance.exports[name]()]));
const treeOk = reading.tree_len === 3 && reading.subject_index === 2;
const withOk =
  reading.matcher_invoked === 1 &&
  reading.probe === 1 &&
  reading.id_match === 1 &&
  reading.child_match === 1 &&
  reading.sibling_match === 0;
const withoutOk =
  reading.matcher_invoked === 0 &&
  reading.probe === SENTINEL &&
  reading.id_match === SENTINEL &&
  reading.child_match === SENTINEL &&
  reading.sibling_match === SENTINEL;
const ok = treeOk && (expect === "with" ? withOk : withoutOk);
console.log(JSON.stringify({ expect, ok, reading, wasmBytes: bytes.length }));
if (!ok) process.exit(1);
