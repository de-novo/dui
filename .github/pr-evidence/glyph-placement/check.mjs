import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
const tools = pathToFileURL(path.resolve("adapters/render-gpui/scripts") + "/");
const { readPng } = await import(new URL("png.mjs", tools));
const { exactMarks, marks } = await import(new URL("picture-diff.mjs", tools));

const dir = process.argv[2];
const facts = JSON.parse(fs.readFileSync(path.join(dir, "sdk/facts.json")));
const variants = [
  "default", "gray", "exact", "both", "hard", "sharp", "free", "metrics",
  "frame", "frameGray", "framePlaced", "frameExact", "frameFree", "rawFree",
];
const changes = new Set(["both", "sharp", "frameExact"]);
const compare = [
  ["both", "layer-exact"],
  ["frameExact", "line-exact-gray"],
  ["frameExact", "layer-exact"],
  ["frameGray", "line-auto-gray"],
  ["framePlaced", "line-exact-smooth"],
  ["frame", "line-auto-smooth"],
];
function ink({ pixels, channels, width }) {
  let sum = 0, x = 0, y = 0, partial = 0;
  for (let i = 0; i < pixels.length; i += channels) {
    const weight = 255 - pixels[i];
    if (!weight) continue;
    if (weight < 255) partial++;
    sum += weight;
    x += weight * (i / channels % width);
    y += weight * Math.floor(i / channels / width);
  }
  assert(sum > 0);
  return { mass: sum / 255, x: x / sum, y: y / sum, partial };
}
function count(mark) {
  let n = 0;
  for (const flag of mark) n += flag;
  return n;
}
const rows = [];
const controls = [];
const discrepancies = new Set();
const fmt = n => n.toFixed(4);
for (const { id, width, height, scale, advance, count: glyphs } of facts) {
  const file = (stage, variant) => path.join(dir, stage, id + "-" + variant + ".png");
  const bytes = (stage, variant) => fs.readFileSync(file(stage, variant));
  const pictures = new Map();
  function image(stage, variant) {
    const f = file(stage, variant);
    if (!pictures.has(f)) {
      const a = readPng(f);
      assert.deepEqual([a.width, a.height], [width * scale, height * scale]);
      pictures.set(f, { a, stats: ink(a) });
    }
    return pictures.get(f);
  }
  const same = (a, b) => bytes(...a).equals(bytes(...b));
  const reports = {};
  for (const v of variants) {
    assert.equal(same(["before",v],["after",v]), !changes.has(v), id + " " + v);
    const report = stage => JSON.parse(fs.readFileSync(file(stage, v) + ".json"));
    const r = report("after");
    assert.deepEqual(report("before"), r);
    assert.deepEqual(r.unresolved, []);
    assert.deepEqual(r.unrenderable, []);
    assert.equal(r.texts.map(t => t.text).join("").length, glyphs, id);
    const width = r.texts.reduce((n,t) => n + t.width, 0);
    if (width !== advance) discrepancies.add(id + " SDK " + advance + " GPUI " + width);
    reports[v] = r;
  }
  for (const [base, list] of [["default",["gray","exact","both","hard","sharp"]],["frame",["framePlaced","frameExact","frameGray"]]]) {
    for (const v of list) assert.deepEqual(reports[v], reports[base]);
  }
  for (const [on, off] of [["both","exact"],["sharp","exact"],["frameExact","framePlaced"]]) {
    assert(same(["before",on],["before",off]));
    assert(!same(["after",on],["after",off]));
  }
  const gray = image("after","both").stats;
  const plain = image("after","gray").stats;
  const sharp = image("after","sharp").stats;
  assert(gray.partial > 0 && sharp.partial === 0);
  assert(!same(["after","both"],["after","gray"]));
  controls.push([id, glyphs, advance, reports.both.texts.reduce((n,t) => n + t.width, 0), gray.partial, sharp.partial, fmt(gray.x - plain.x),
    ...["default","metrics","rawFree","frame","frameFree","frameExact"].map(v => fmt(image("after",v).stats.y))]);
  for (const [variant, reference] of compare) {
    const {a: target, stats: goal} = image("sdk", reference);
    if (reference === "line-exact-gray") {
      const older = image("before", variant).stats.mass;
      const newer = image("after", variant).stats.mass;
      assert(Math.abs(newer - goal.mass) < Math.abs(older - goal.mass));
    }
    for (const stage of ["before","after"]) {
      const {a, stats} = image(stage, variant);
      rows.push([id,variant,reference,stage,fmt(stats.mass),fmt(goal.mass),fmt(stats.mass/goal.mass),
        fmt(stats.x-goal.x),fmt(stats.y-goal.y),count(exactMarks(a,target,2)),count(marks(a,target,24))]);
    }
  }
}
function save(name, header, rows) {
  fs.writeFileSync(path.join(dir, name + ".tsv"), [header,...rows.map(row=>row.join("\t"))].join("\n")+"\n");
}
save("ink", "case variant reference stage mass target ratio dx dy exact2 marks24".replaceAll(" ","\t"), rows);
save("controls", "case glyphs sdkAdvance gpuiAdvance grayEdges hardEdges grayDeltaX defaultY metricsY rawFreeY frameY frameFreeY frameExactY".replaceAll(" ","\t"), controls);
console.log(facts.length + " cases, " + variants.length + " variants per case, " + rows.length + " comparisons");
if (discrepancies.size) {
  console.error("SDK advance mismatches on both revisions", ...discrepancies);
  process.exitCode = 1;
}
