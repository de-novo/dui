// Compare the effects of changing just the tick input, including the colors
// before and after. A matching transition cannot clear a failed full picture.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";

const home = join(import.meta.dirname, "../appkit-ticks");
const scores = readFileSync(join(home, "scores.tsv"), "utf8")
  .trimEnd()
  .split("\n")
  .map((line) => line.split("\t"));
function pair(view: string, key: string) {
  const rows = scores.filter(([v, k]) => v === view && k === key);
  assert.equal(rows.length, 1);
  const [, , name, , gap, sdk, , draw] = rows[0];
  assert.equal(key, name);
  const image = (prefix: string, expected: string) => {
    const pixels = Buffer.from(readPng(join(home, view + "-" + prefix + key + ".png")).pixels);
    assert.equal(createHash("sha256").update(pixels).digest("hex"), expected);
    return pixels;
  };
  const a = image("sdk-", sdk),
    b = image("", draw);
  assert.equal(a.length, b.length);
  let mismatch = 0;
  for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) mismatch++;
  assert.ok(mismatch > 0);
  assert.equal(mismatch, Number(gap));
  return { a, b, mismatch };
}
const rows = [
  "view\tfrom\tto\tchangedSDK\tchangedGPUI\tsdkOnly\tgpuiOnly\tcolorDisagreements\tfromFullGap\ttoFullGap",
];
for (const view of ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"]) {
  const from = pair(view, "above");
  for (const key of ["below", "ends", "plain"]) {
    const to = pair(view, key);
    assert.equal(from.a.length, to.a.length);
    let sdk = 0,
      gpui = 0,
      missed = 0,
      extra = 0,
      wrong = 0;
    for (let i = 0; i < from.a.length; i += 4) {
      const a = from.a.readUInt32LE(i),
        b = from.b.readUInt32LE(i);
      const x = to.a.readUInt32LE(i),
        y = to.b.readUInt32LE(i);
      if (a !== x) sdk++;
      if (b !== y) gpui++;
      if (a !== x && b === y) missed++;
      if (a === x && b !== y) extra++;
      if (a !== x && b !== y && (a !== b || x !== y)) wrong++;
    }
    assert.ok(sdk > 0);
    rows.push(
      [view, "above", key, sdk, gpui, missed, extra, wrong, from.mismatch, to.mismatch].join("\t"),
    );
  }
}
console.log(rows.join("\n"));
