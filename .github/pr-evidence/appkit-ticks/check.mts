// node check.mts WORKDIR [--record] after rendering both stages
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import type { Report } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
const sha = (data: Uint8Array) => createHash("sha256").update(data).digest("hex");
const record = process.argv.includes("--record");
const home = import.meta.dirname;
const rows = ["view\tcase\tsdk\tbeforeDifferent\tafterDifferent\tsdkRGBA\tbeforeRGBA\tafterRGBA"];
const levels = [
  "above",
  "one",
  "fraction",
  "below",
  "default",
  "ends",
  "uneven",
  "all",
  "minor",
  "plain",
  "above-token",
  "above-inherit",
];
const copies = [
  "tint",
  "other",
  "mixed",
  "alpha",
  "omitted",
  "white",
  "nested",
  "removed",
  "alternate",
  "mixed-inherit",
  "mixed-token",
  "tint-token",
];
function diff(a: Buffer, b: Buffer) {
  assert.equal(a.length, b.length);
  let count = 0;
  for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) count++;
  return count;
}
for (const [width, height] of [
  [390, 844],
  [1440, 920],
])
  for (const scale of [1, 2]) {
    const view = width + "x" + height + "-" + scale;
    const dir = join(process.argv[2], view);
    const load = (name: string) => JSON.parse(fs.readFileSync(join(dir, name + ".json"), "utf8"));
    const saved = new Map<string, string>();
    const capture = (key: string, data: Buffer) => {
      const path = join(home, view + "-" + key + ".png");
      if (record) writePng(path, width * scale, height * scale, data);
      const png = readPng(path);
      assert.deepEqual([png.width, png.height, png.channels], [width * scale, height * scale, 4]);
      assert.ok(png.pixels.equals(data), key);
    };
    for (const name of [...levels, ...copies]) {
      const level = levels.includes(name);
      const ref = name === "mixed-inherit" ? "nested" : name.split("-")[0];
      const { inputs, observations } = load(ref);
      const original = fs.readFileSync(join(dir, ref + ".rgba"));
      assert.equal(original.length, width * height * scale * scale * 4);
      const render = (stage: string) => {
        const key = stage + "-" + name + ".png";
        const report: Report = load(key);
        assert.equal(report.error, undefined);
        assert.deepEqual(report.unresolved, []);
        assert.deepEqual(report.unrenderable, []);
        const baseline = stage === "before" && level;
        assert.deepEqual(
          report.open,
          baseline ? [{ node: "case.0", what: "The tick marks under the bar" }] : [],
        );
        const boxes = Object.fromEntries(
          report.boxes.map((b) => [b.id, [b.x, b.y, b.width, b.height]]),
        );
        if (!level) assert.deepEqual(boxes, observations);
        else {
          assert.deepEqual(boxes["case.0"], observations.frame);
          const ticks = report.boxes
            .filter((b) => b.id.includes("-tick."))
            .sort((a, b) => a.x - b.x);
          assert.equal(ticks.length, baseline ? 0 : inputs.ticks);
          if (!baseline) {
            const marks = observations.marks;
            assert.equal(marks.length, inputs.ticks);
            for (const [i, tick] of ticks.entries()) {
              const [x, y, w, h] = marks[i];
              assert.deepEqual([tick.x, tick.width], [x, w]);
              assert.ok(tick.y >= y && tick.y + tick.height <= y + h);
            }
          }
        }
        const png = readPng(join(dir, key));
        assert.deepEqual([png.width, png.height, png.channels], [width * scale, height * scale, 4]);
        return png.pixels;
      };
      const old = render("before"),
        fresh = render("after");
      const prior = diff(original, old),
        now = diff(original, fresh);
      if (level) {
        assert.ok(now < prior, view + " " + name);
        for (const [x, y, w, h] of observations.marks) {
          for (let t = y * scale; t < (y + h) * scale; t++) {
            const start = (t * width + x) * scale * 4;
            const end = start + w * scale * 4;
            assert.ok(
              original.subarray(start, end).equals(fresh.subarray(start, end)),
              view + " " + name + " " + [x, t],
            );
          }
        }
      } else assert.deepEqual([prior, now], [0, 0]);
      saved.set(name, sha(fresh));
      rows.push([view, name, ref, prior, now, sha(original), sha(old), sha(fresh)].join("\t"));
      if (name === "above") capture("before", old);
      if (["above", "below", "ends", "plain", "nested", "removed", "alternate"].includes(name)) {
        capture("sdk-" + name, original);
        capture(name, fresh);
      }
    }
    for (const [a, b] of [
      ["above", "below"],
      ["above", "default"],
      ["above", "ends"],
      ["above", "plain"],
      ["nested", "alternate"],
      ["nested", "removed"],
      ["mixed", "other"],
      ["mixed", "omitted"],
    ])
      assert.notEqual(saved.get(a), saved.get(b));
    for (const [a, b] of [
      ["below", "default"],
      ["minor", "plain"],
      ["uneven", "ends"],
      ["above", "above-token"],
      ["above", "above-inherit"],
      ["nested", "mixed-inherit"],
      ["mixed", "removed"],
      ["white", "omitted"],
    ])
      assert.equal(saved.get(a), saved.get(b));
  }
const result = rows.join("\n") + "\n";
const scores = join(home, "scores.tsv");
if (record) fs.writeFileSync(scores, result);
assert.equal(fs.readFileSync(scores, "utf8"), result);
console.log(rows.length - 1, "full-window comparisons");
