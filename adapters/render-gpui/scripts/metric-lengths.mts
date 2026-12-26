// Full-window Flutter evidence. Only a complete replay may publish equivalent lengths.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, drawInDui, option } from "./chrome-models.mjs";
import {
  axes,
  compareBoxes,
  family,
  inputs,
  model,
  read,
  scenes,
  sizes,
  wrongFace,
} from "./metric-lengths/flutter.mts";
import {
  alternatives,
  effect,
  ready,
  restored,
  samePicture,
  units,
  type Node,
  type Report,
} from "./metric-lengths/proof.mts";
import { readPng } from "./png.mjs";
import { host, publish } from "./metric-lengths/ledger.mts";
import { proofsPath, valueWords } from "./platform-proofs.mjs";

type Score = {
  width: number;
  height: number;
  scale: number;
  cell: string;
  basis: number;
  value: number;
  changed: number;
  omission: number;
  difference: number;
  finding: string;
};

function renders(dir: string, width: number, height: number, scale: number) {
  const picture = (name: string) => join(dir, name + ".png");
  const scheduled = new Set<string>();
  return {
    async batch(label: string, trees: Record<string, Node>) {
      const list = join(dir, label + ".tsv");
      const jobs = Object.entries(trees).map(([name, root]) => {
        assert.ok(!scheduled.has(name));
        scheduled.add(name);
        const file = join(dir, name + ".json");
        fs.writeFileSync(file, JSON.stringify(model(root)));
        return [file, picture(name), width, height, scale, 1].join("\t");
      });
      fs.writeFileSync(list, jobs.join("\n") + "\n");
      await drawInDui(list);
    },
    report(name: string): Report {
      return read(picture(name) + ".json");
    },
    png(name: string) {
      return readPng(picture(name));
    },
  };
}

async function check(out: string, source: string, width: number, height: number, scale: number) {
  const size = width + "x" + height;
  const native = join(source, size, "native");
  const dir = join(out, size + "-" + scale);
  fs.mkdirSync(dir);
  const draw = renders(dir, width, height, scale);
  const trees = inputs(native);
  const missing = wrongFace(trees.given, "Absent metric proof face");
  const latin = wrongFace(trees.given, "Roboto Mono");
  await draw.batch("controls", { ...trees, missing, latin });
  const given = draw.report("given");
  const base = draw.png("given");
  assert.deepEqual([base.width, base.height], [width * scale, height * scale]);
  for (const scene of scenes) {
    const report = draw.report(scene);
    ready(report);
    compareBoxes(report, native, scene);
    assert.deepEqual(report.fontUnits, given.fontUnits);
    samePicture(draw.png(scene), readPng(join(native, scene + "-" + scale + ".png")));
  }
  // A missing family and a real face without 水 must both fail the
  // renderer's check, independent of the caller checking the family name.
  for (const name of ["missing", "latin"]) {
    const report = draw.report(name);
    assert.equal(
      report.fontUnits["case.0"]?.unavailable,
      name === "missing" ? "missing face" : "missing metric glyph",
    );
    assert.throws(() => alternatives(trees.given, "widthStep", report, family));
  }
  const scores: Score[] = [];
  for (const axis of axes) {
    const property = axis.toLowerCase() + "Step";
    const other = "other" + axis;
    const omitted = "no" + axis;
    const adjusted = draw.png(other);
    const omission = effect(base, draw.png(omitted));
    const difference = effect(base, adjusted);
    const direct = draw.report(other);
    assert.notDeepEqual(given.boxes, direct.boxes);
    assert.notDeepEqual(given.boxes, draw.report(omitted).boxes);
    const same = alternatives(trees.given, property, given, family);
    const changed = alternatives(trees[other], property, direct, family);
    const variants: Record<string, Node> = {};
    for (const item of same) variants[property + "-" + item.unit] = item.tree;
    for (const item of changed) variants[other + "-" + item.unit] = item.tree;
    await draw.batch(axis, variants);
    for (const [index, { unit, value, cell, basis, original }] of same.entries()) {
      assert.equal(changed[index].unit, unit);
      assert.notEqual(changed[index].value, value);
      const equalName = property + "-" + unit;
      const variantName = other + "-" + unit;
      restored(given, draw.report(equalName));
      restored(direct, draw.report(variantName));
      samePicture(base, draw.png(equalName));
      samePicture(adjusted, draw.png(variantName));
      scores.push({
        width,
        height,
        scale,
        cell,
        basis,
        value,
        changed: changed[index].value,
        omission,
        difference,
        finding:
          "same picture as the proven style.size_steps-material3 (dark) with " +
          valueWords(original),
      });
    }
  }
  console.log(size, scale + "x", scores.length, "equivalent lengths and changed amounts verified");
  return scores;
}

export function summarize(rows: Score[]) {
  const needed = new Set<string>();
  for (const [w, h] of sizes)
    for (const scale of [1, 2])
      for (const axis of axes)
        for (const unit of units) {
          needed.add(
            [w, h, scale, "style." + axis.toLowerCase() + "Step=length:" + unit].join("/"),
          );
        }
  const cells: Record<string, string> = {};
  for (const { width, height, scale, cell, finding, omission, difference } of rows) {
    assert.ok(
      needed.delete([width, height, scale, cell].join("/")),
      "unexpected or duplicate case",
    );
    assert.ok(omission > 8 && difference > 8);
    assert.match(finding, /^same picture as the proven /);
    if (cells[cell]) assert.equal(finding, cells[cell]);
    cells[cell] = finding;
  }
  assert.equal(needed.size, 0, "incomplete proof");
  return cells;
}

export async function runMetrics() {
  assert.equal(option("--host", host), host);
  const filter = option("--filter");
  if (filter) assert.equal(filter, "style.size_steps-material3");
  const recording = process.argv.includes("--proofs");
  if (recording) assert.ok(!process.argv.includes("--filter"), "cannot publish a filtered run");
  for (const arg of process.argv.slice(2).filter((x) => x.startsWith("--"))) {
    assert.ok(
      [
        "--metric-lengths",
        "--filter",
        "--host",
        "--proofs",
        "--host-data",
        "--tool",
        "--out",
      ].includes(arg),
      "unknown metric option " + arg,
    );
  }
  const source = resolve(option("--host-data", ".github/pr-evidence/flutter-metric-lengths"));
  const base = resolve(option("--out", "target/metric-checks"));
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(join(base, "proof-"));
  console.log("Metric proof directory", out);
  process.env.DUI_DRAW_FONTS = join(adapterRoot, "fonts");
  process.env.DUI_DRAW_BOXES = "1";
  process.env.DUI_DRAW_FONT_UNITS = "1";
  const scores: Score[] = [];
  for (const [w, h] of sizes)
    for (const scale of [1, 2]) scores.push(...(await check(out, source, w, h, scale)));
  const findings = summarize(scores);
  fs.writeFileSync(join(out, "scores.json"), JSON.stringify(scores, null, 2) + "\n");
  fs.writeFileSync(join(out, "equivalences.json"), JSON.stringify(findings, null, 2) + "\n");
  if (recording) {
    const file = option("--proofs");
    publish(file && !file.startsWith("--") ? resolve(file) : proofsPath, findings);
  }
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) await runMetrics();
