import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { drawInDui, repoRoot } from "../chrome-models.mjs";
import { read, sizes } from "../metric-lengths/flutter.mts";
import { effect, ready, restored, samePicture, type Report } from "../metric-lengths/proof.mts";
import { readPng } from "../png.mjs";
import { examples, fields, negative, versions, type Doc } from "./fields.mts";

const negatives = [
  ["missing", "Absent metric proof face", "missing face"],
  ["latin", "Roboto Mono", "missing metric glyph"],
];
async function draw(out: string, w: number, h: number, z: number, docs: Map<string, Doc>) {
  const pairs: string[] = [],
    jobs: string[] = [];
  for (const [name, doc] of docs) {
    const path = join(out, name);
    fs.writeFileSync(path + ".json", JSON.stringify(doc), { flag: "wx" });
    pairs.push(path + ".json", path + ".expanded");
    jobs.push([path + ".expanded", path + ".png", w, h, z, z].join("\t"));
  }
  execFileSync(join(repoRoot, "target/debug/examples/expand_controls"), pairs, {
    stdio: "inherit",
  });
  const list = join(out, "jobs.tsv");
  fs.writeFileSync(list, jobs.join("\n") + "\n");
  await drawInDui(list);
}
async function trial(dir: string, out: string, w: number, h: number, z: number) {
  fs.mkdirSync(out, { recursive: true });
  const docs = fields(dir, w, h),
    [off, other, wide] = docs;
  const direct = new Map(examples.map((name, i) => [name, docs[i]]));
  for (const [tag, face] of negatives)
    for (const id of ["case", "root"]) direct.set(tag + id, negative(wide, id, face));
  await draw(out, w, h, z, direct);
  const report = (name: string): Report => read(join(out, name + ".png.json"));
  const image = (name: string) => readPng(join(out, name + ".png"));
  const original = examples.map((name, i) => {
    const png = readPng(join(dir, name + ".png"));
    assert.deepEqual([png.width, png.height], [w * z, h * z]);
    samePicture(png, image(name));
    const actual = report(name);
    ready(actual);
    const widths = actual.boxes.filter((b) => b.id.endsWith("-caret")).map((b) => b.width);
    const sdk = read(join(dir, name + ".geometry.json"));
    assert.equal(sdk.width, [2, 6, 10][i]);
    assert.deepEqual(widths, [sdk.cursor[2]]);
    assert.equal(sdk.cursor[2], sdk.width);
    return png;
  });
  for (const [tag, face, reason] of negatives)
    for (const id of ["case", "root"]) {
      const bad = report(tag + id);
      assert.deepEqual(bad.fontUnits[id], { unavailable: reason });
      assert.throws(
        () => versions(negative(wide, id, face), negative(off, id, face), bad),
        /unverified face or glyphs/,
      );
    }
  const visible = [
    effect(original[2], original[0]),
    effect(original[2], original[1]),
    effect(original[1], original[0]),
  ];
  const cases = new Map<string, Doc>(),
    expected = new Map<string, string>();
  const rows = [other, wide].map((doc, i) =>
    versions(doc, off, report(examples[i + 1])).map((v) => {
      const key = examples[i + 1] + "-" + v.unit;
      cases.set(key, v.rewritten);
      cases.set(key + "-removed", v.removed);
      expected.set(key, examples[i + 1]);
      expected.set(key + "-removed", examples[0]);
      return { unit: v.unit, value: v.value, basis: v.basis };
    }),
  );
  await draw(out, w, h, z, cases);
  for (const [name, base] of expected) {
    try {
      restored(report(base), report(name));
      samePicture(image(base), image(name));
    } catch (cause) {
      throw new Error("Failed " + name + " at " + out, { cause });
    }
  }
  return { w, h, z, visible, rows };
}
export async function replay(input: string, output: string) {
  const scores = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const key = w + "x" + h + "/" + z;
      scores.push(await trial(resolve(input, key), resolve(output, key), w, h, z));
      console.log(key, "SDK original, alternate, omission, 4 negatives and 40 redraws verified");
    }
  fs.writeFileSync(join(output, "scores.json"), JSON.stringify(scores, null, 2) + "\n");
  return scores;
}
