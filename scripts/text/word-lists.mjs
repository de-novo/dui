#!/usr/bin/env node
// Packs the word lists line breaking needs for scripts without spaces between words (UAX #14
// class SA): Thai, Lao, Khmer and Burmese. The lists are the ones of the ICU in Chrome.
//   node scripts/text/word-lists.mjs [--from DIR]
// writes rules/text/words/<script>.bin and rules/text/words/LICENSES.txt. DIR holds downloaded
// <script>dict.txt files; without it they are fetched at the pinned commit.
//
// A file is the sorted list of words. Each word is one byte with the number of characters it
// shares with the word before, then its other characters, one byte each: the offset from the
// start of the Unicode block, or 0x7e and 0x7f for ZWNJ and ZWJ. The last one has bit 7 set.
// A few Burmese entries with letters past U+107F, such as Shan digits, are left out.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const commit = "a5e4892463cf0a74ad82131b0285ad3eb8b218f1";
const base = `https://chromium.googlesource.com/chromium/deps/icu/+/${commit}/source/data/brkitr/dictionaries`;
const lists = [
  { name: "thai", block: 0x0e00, sha256: "3166abde40c0f44ab91c28f5ce96d7d1472cb7882e1c0bda0a72f8f69dba4274" },
  { name: "lao", block: 0x0e80, sha256: "d2c4f10b0e80abaa59ef7dcdac0d1adedb785e2f4f40f4f7ff79f87e36bb55f2" },
  { name: "khmer", block: 0x1780, sha256: "d06150c5e27b1852f89198de7e84f5b71fb9250f0735acd6d0526f343226bed5" },
  { name: "burmese", block: 0x1000, sha256: "61d8abc3d9102b2f9bf0c9f44db0d7ab89b18172d8cd26832e4c83174bd8673b" },
];
const out = path.resolve(import.meta.dirname, "../../rules/text/words");
const at = process.argv.indexOf("--from");
const from = at < 0 ? undefined : process.argv[at + 1];

async function read({ name, sha256 }) {
  const bytes = from
    ? fs.readFileSync(path.join(from, `${name}dict.txt`))
    : Buffer.from(await (await fetch(`${base}/${name}dict.txt?format=TEXT`)).text(), "base64");
  const found = crypto.createHash("sha256").update(bytes).digest("hex");
  if (found !== sha256) throw new Error(`${name}dict.txt has sha256 ${found}, not ${sha256}`);
  return bytes.toString("utf8").replace(/^\ufeff/, "");
}

function code(ch, block) {
  const point = ch.codePointAt(0);
  if (point === 0x200c) return 0x7e;
  if (point === 0x200d) return 0x7f;
  const offset = point - block;
  if (offset < 0) throw new Error(`U+${point.toString(16)} is outside the block`);
  return offset;
}

const compare = (a, b) => {
  for (let index = 0; index < Math.min(a.length, b.length); index += 1) {
    if (a[index] !== b[index]) return a[index] - b[index];
  }
  return a.length - b.length;
};

fs.mkdirSync(out, { recursive: true });
let notices = `The word lists in this folder are made from the ICU of Chromium (${commit},\nUnicode-3.0, https://www.unicode.org/license.txt) by scripts/text/word-lists.mjs.\nThe notices at the start of each source file follow.\n`;
for (const list of lists) {
  const text = await read(list);
  const lines = text.split(/\r?\n/);
  const words = lines
    .map((line) => line.replace(/#.*/, "").trim())
    .filter(Boolean)
    .map((word) => [...word].map((ch) => code(ch, list.block)))
    .filter((word) => word.every((code) => code < 0x80))
    .sort(compare);
  const bytes = [];
  let previous = [];
  for (const word of words) {
    let shared = 0;
    while (shared < word.length && word[shared] === previous[shared]) shared += 1;
    if (shared === word.length) continue;
    const rest = word.slice(shared);
    rest[rest.length - 1] |= 0x80;
    bytes.push(shared, ...rest);
    previous = word;
  }
  fs.writeFileSync(path.join(out, `${list.name}.bin`), Buffer.from(bytes));
  const notice = lines.filter((line) => /^\s*#/.test(line)).map((line) => line.replace(/^\s*#\s?/, "").trimEnd());
  notices += `\n${list.name}dict.txt\n${"-".repeat(list.name.length + 8)}\n${notice.join("\n").trim()}\n`;
  console.log(`${list.name}: ${words.length} words, ${bytes.length} bytes`);
}
fs.writeFileSync(path.join(out, "LICENSES.txt"), notices);
