#!/usr/bin/env node
// Packs the hyphenation patterns automatic hyphenation needs (Liang's method). They come from
// the hyph-utf8 collection, and only files under a permitted permissive license are taken.
//   node scripts/text/hyphenation.mjs [--from DIR]
// writes rules/text/hyphenation/<language>.txt and rules/text/hyphenation/LICENSES.txt. DIR
// holds downloaded hyph-<language>.tex files; without it they are fetched at the pinned commit.
//
// A file has three lines: the fewest letters before and after a hyphen, the patterns, and the
// words with a fixed hyphenation.
//
// Not taken, because of their license (LPPL, GPL, or a text of their own): ca, cs, en-US, eo,
// eu, fi, gl, hr, hsb, hu, hy, ia, id, is, kk, kmr, lv, mk, nb, nn, ro, ru, sa, sr, sv, th
// and tr.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const commit = "5684c0f51c0b81133db2efbe60a408b4155a3ff5";
const base = `https://raw.githubusercontent.com/hyphenation/tex-hyphen/${commit}/hyph-utf8/tex/generic/hyph-utf8/patterns/tex`;
// The language, the name of its file, and the SHA-256 of the file.
const lists = [
  ["af", "af", "a5de62ec8e5fd38251de838d8ebbdc44b21c76d30e9b486005fbfa641a93abe6"],
  ["as", "as", "c0d23a0364983038ee73fdc9ee54dc8faa23d38111991b7c5c2b31833f22a050"],
  ["be", "be", "ce0c69d86e03c40bdd0ab9f4535cee2503fe2894590380e45a99974f029cea6f"],
  ["bg", "bg", "d37886f8cecea60bf829e4dd9dc1107aea8e8ee3eb92425423534bafac5f59b0"],
  ["bn", "bn", "b44ca65373a702020d5ffbf1acdffa78f5b4d3259b4f18a12a88b2a71ae2445d"],
  ["cy", "cy", "22c4d441e790c035bd208c4cccbe9a8254ab81c3da0ca0a8b062f8ed34f3e14c"],
  ["da", "da", "23e0a50f0c20d632be06f973e700323463961eac737bb14f6c3787675a4f5575"],
  ["de", "de-1996", "374ad1ce3263f8a2791ec070ef9b516c532dae64456f3fb656e617e8ae53a9d3"],
  ["el", "el-monoton", "a3aa9ecba9c00dd958a2b1d1d3b3aa851701f6d0027ef9cc9d7365e432c5acb0"],
  ["en-gb", "en-gb", "e95bb4ab350f620c41c231c4785d7bdb4f91949d3e631b30e08b3ead3c340a52"],
  ["es", "es", "6a2e5f39a991a23d1cd8a23dbd0f6fe96a9f07561a6695f4f3320f47030e236c"],
  ["et", "et", "617abc528446e33c1690a3d13ae7629292d2f00557b1b4ec96cb2a1d790ac090"],
  ["fr", "fr", "526cad6fe8f52fcd3caa3fcaf667cb1740cfc14bca198680e00dc343a84594de"],
  ["fur", "fur", "1987a744179d443677258f9ac0ef941fd2673e235aa576c20da64e352c95f6aa"],
  ["ga", "ga", "7856cb341fd978b910c3807aa6918b39791e2f507d803253daccb5c71bbc02c6"],
  ["gu", "gu", "7b9f11a5fb0ab27bad7ed3a0b9dbb1ef33d67050069610cc7630de35d2a34cda"],
  ["hi", "hi", "a55a2766d7e1c2d36991f4fccfef639016721b41593029043c2d13bc340ef632"],
  ["it", "it", "6ce56ed6ed2ca7c0688838e366e6595e0429f984f4fc6e96ec045cebb1e76a47"],
  ["ka", "ka", "909f290e3a018e6b28692606ed2c1cf26d64f2d8bb1ec43e6133aba6d4704759"],
  ["kn", "kn", "2f88ea093e99239f7c22a2b26455fcebec7a9dbcbfbfd73683582ea3af5fc99c"],
  ["la", "la", "84e0be1877beaf6d1d7a83d5639fb65a0e0645cd2447b0dbccfa5e63565abdfd"],
  ["lt", "lt", "6162b566620367abb827ba1457567e7a79680596919886a7138e48b346e983d1"],
  ["ml", "ml", "b37b1446d79587003d85887731df822aa01afea2f6d8cc5728d55e00a92edb8d"],
  ["mn", "mn-cyrl", "22903e12e25e5348d7c2285f8d3173215540296e1b47f38515936618993988fa"],
  ["mr", "mr", "dd033b789f381081fbf05a976e34790b566f40ddcd276790f581b15b62eca844"],
  ["nl", "nl", "d21499bfbee53e4d50e867ef92a41fd28b65725d7c91c980e4f8f02889bf6b2a"],
  ["oc", "oc", "0a968a3588697da7c0ef13f219f45973fc75c08e8ee9253ff1a4bf567167c8fb"],
  ["or", "or", "a028fb9f5554f709cbc3f073873e5771b2b669e3725c9888d917c38152d8ea0b"],
  ["pa", "pa", "7582a5ac2e6959d64c13b3f2cee41222c810f1e0ed6b29c870da657fee09442a"],
  ["pl", "pl", "83ddbbd21bc06a44bc4f4a4c49c38782e809cff5f026b764c044daa29e818843"],
  ["pms", "pms", "a5af2db65a7bc27318c3d0300d1a3ef332997a6d447a572aa728e0710ac3243e"],
  ["pt", "pt", "c110a39e501db372d1d755e1c64464321a2efa7d8e9617f66001000389b941f2"],
  ["rm", "rm", "e79c432ffdf1611a23ed9368ee25612a8e7bde78f6cff24a8f6a36abd02440c9"],
  ["sk", "sk", "55b51962da5ad3f48ff62007006ecb7768bf2665e407c920e968d08b10b40369"],
  ["sl", "sl", "27da982d03b881fe84f1c4fb42ba0948f33e01a3a44eaa5ebd07e01d20c72691"],
  ["sq", "sq", "632e3c5c02d0f2260b4195e7b6e9f6e348c2deb57c61d2a0dc832209a332ee9f"],
  ["ta", "ta", "7154ee4519ae5fcebbb2c1d05fd7f19820b53db8b84dbaea34e6a6f6a8fd4642"],
  ["te", "te", "101a8f1664ea5a7520e06f07f0275c9bdf6ad3de63d6f74c4f44fd1369396ccd"],
  ["tk", "tk", "801ef59c14dab4fec0a9ae178632e63b8ef9f0362dcea74f4a3689a4a7908690"],
  ["uk", "uk", "9f57d9593f4b8a93e033f7f9649aaf3abb49d17117cbd987692b626e13374c55"],
];
const out = path.resolve(import.meta.dirname, "../../rules/text/hyphenation");
const at = process.argv.indexOf("--from");
const from = at < 0 ? undefined : process.argv[at + 1];

async function read(name, sha256) {
  const bytes = from
    ? fs.readFileSync(path.join(from, `hyph-${name}.tex`))
    : Buffer.from(await (await fetch(`${base}/hyph-${name}.tex`)).arrayBuffer());
  const found = crypto.createHash("sha256").update(bytes).digest("hex");
  if (found !== sha256) throw new Error(`hyph-${name}.tex has sha256 ${found}, not ${sha256}`);
  return bytes.toString("utf8");
}

fs.mkdirSync(out, { recursive: true });
let notices = `The hyphenation patterns in this folder are made from the hyph-utf8 collection\n(https://github.com/hyphenation/tex-hyphen, ${commit}) by scripts/text/hyphenation.mjs.\nThe notices at the start of each source file follow. Of a file under more than one license,\nthis project uses the MIT license.\n`;
for (const [language, name, sha256] of lists) {
  const text = await read(name, sha256);
  const header = text.slice(0, text.search(/^\\/m));
  if (!/name: MIT\b|licenses\/MIT|BSD-3|3-clause BSD/i.test(header)) throw new Error(`${name}: license`);
  const code = text.replace(/%.*/g, "");
  const words = (command) => (code.match(new RegExp(`\\\\${command}\\s*\\{([^}]*)\\}`))?.[1] ?? "").split(/\s+/).filter(Boolean);
  const least = (side) => Number(header.match(new RegExp(`typesetting:[^]*?${side}:\\s*(\\d+)`))?.[1] ?? 2);
  const patterns = [...new Set(words("patterns"))];
  const lines = [`${least("left")} ${least("right")}`, patterns.join(" "), words("hyphenation").join(" ")];
  fs.writeFileSync(path.join(out, `${language}.txt`), `${lines.join("\n")}\n`);
  const notice = header.split("\n").map((line) => line.replace(/^%\s?/, "").trimEnd()).join("\n").trim();
  notices += `\nhyph-${name}.tex\n${"-".repeat(name.length + 9)}\n${notice}\n`;
  console.log(`${language}: ${patterns.length} patterns, ${words("hyphenation").length} words`);
}
fs.writeFileSync(path.join(out, "LICENSES.txt"), notices);
