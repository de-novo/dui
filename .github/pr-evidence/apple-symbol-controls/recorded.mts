// Replay all SDK pixels without rerasterizing them. The separate fresh
// run compares the full table, including the native digest, byte for byte.
import assert from "node:assert/strict";
import fs from "node:fs";
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { screens } from "../apple-symbol-modes/records.mts";
import { digest } from "../apple-symbol-modes/check.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const [out, tool, expand] = process.argv.slice(2);
const home = import.meta.dirname;
const inputs = fs
  .readFileSync(join(home, "facts.jsonl"), "utf8")
  .trimEnd()
  .split("\n")
  .map((s) => JSON.parse(s));
const archive = join(home, "captures");
const observed = ["id\toriginal\trepeat\tchangedPixels\tpeakError\toverTwo"];
const changed = new Set();
const repeated = [];
const expected = new Map(
  fs
    .readFileSync(join(home, "scores.tsv"), "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((line) => {
      const [name, sdk] = line.split("\t");
      return [name, sdk] as const;
    }),
);
for (const [w, h] of screens)
  for (const scale of [1, 2]) {
    const dir = join(out, w + "x" + h + "-" + scale);
    fs.mkdirSync(dir);
    const rows = inputs.filter((r) => r.width === w && r.height === h && r.scale === scale);
    assert.equal(rows.length, 72);
    fs.writeFileSync(join(dir, "facts.json"), JSON.stringify(rows));
    for (const { id } of rows) {
      const src = join(archive, id + "-sdk.png");
      fs.copyFileSync(src, join(dir, id + "-sdk.png"));
      const repeat = join(home, "repeat", id + "-sdk.png");
      const second = process.argv[5]
        ? join(process.argv[5], w + "x" + h + "-" + scale, id + "-sdk.png")
        : fs.existsSync(repeat)
          ? repeat
          : src;
      const hash = digest(readPng(second));
      repeated.push([id, hash].join("\t"));
      assert.equal(hash !== expected.get(id), fs.existsSync(repeat));
      if (!fs.existsSync(repeat)) continue;
      assert.equal(hash, digest(readPng(repeat)));
      const a = readPng(src),
        b = readPng(repeat);
      assert.deepEqual([a.width, a.height, a.channels], [b.width, b.height, b.channels]);
      let count = 0,
        peak = 0,
        over = 0;
      for (let j = 0; j < a.pixels.length; j += 4) {
        let delta = 0;
        for (let k = 0; k < 4; k++)
          delta = Math.max(delta, Math.abs(a.pixels[j + k] - b.pixels[j + k]));
        if (delta) count++;
        if (delta > 2) over++;
        peak = Math.max(delta, peak);
      }
      assert.ok(count > 0);
      observed.push([id, digest(a), digest(b), count, peak, over].join("\t"));
      changed.add(id);
    }
    execFileSync(process.execPath, [join(home, "check.mts"), dir, tool, expand], {
      stdio: "inherit",
    });
  }
assert.equal(changed.size, 7);
fs.writeFileSync(join(out, "repeat-hashes.tsv"), repeated.join("\n") + "\n");
fs.writeFileSync(join(out, "repeat.tsv"), observed.join("\n") + "\n");
execFileSync(process.execPath, [join(home, "summary.mts"), out], { stdio: "inherit" });
const results = fs.readFileSync(join(out, "scores.tsv"), "utf8").trimEnd().split("\n").slice(1);
const series = new Map<string, number>();
for (const line of results) {
  const fields = line.split("\t"),
    id = fields[0],
    key = id.split("-")[0] + " " + fields.at(-2);
  if (fields.at(-1) === "shown" && !changed.has(id) && !changed.has(id.replace(/[^-]+$/, "off")))
    series.set(key, (series.get(key) ?? 0) + 1);
}
const complete = [...series.entries()]
  .filter(([, n]) => n === 8)
  .map(([key]) => key)
  .sort();
assert.deepEqual(complete, [
  "flat style.symbolColorRenderingMode=auto",
  "flat style.symbolColorRenderingMode=flat",
  "thermometer style.symbolVariableValueMode=draw",
  "value style.symbolVariableValue=number",
  "variant style.symbolVariant=rectangle",
]);
console.log("Two matching captures per example in", complete);
