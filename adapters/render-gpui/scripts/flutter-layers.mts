// node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-layers
//   [--out <scratch>] [--proofs <new-file>] [--json <scores>] [--tool <draw-models>]
//   [--check-ledger] compares the complete replay with the committed record.
// The layer host always checks both sizes and both scales before reporting any cell.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { optionPath } from "./option-path.mts";
import { adapterRoot, drawInDui, option, repoRoot } from "./chrome-models.mjs";
import { checkReport, compareScene } from "./flutter-layers/check.mts";
import { measuredScene, sizes, targets } from "./flutter-layers/source.mts";
import { hostFindings, proofsPath, readProofs, writeHostProofs } from "./platform-proofs.mjs";
import { readPng } from "./png.mjs";

const host = "flutter-layers";
const scales = [1, 2];
const captures = ".github/pr-evidence/flutter-layer-blend";
const archive = path.join(repoRoot, captures);
const source = `Flutter 3.50.4 Canvas.saveLayer from ${captures}/{390x844,1440x920}/native at 1x and 2x`;
const entry = { host, source, options: [] };
const check =
  "node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-layers --filter modes --check-ledger";

type Score = { width: number; height: number; scale: number; cell: string; visible: number };

export function findings(scores: Score[]) {
  const required = new Set<string>();
  for (const [w, h] of sizes)
    for (const scale of scales)
      for (const { cell } of targets) {
        required.add([w, h, scale, cell].join("/"));
      }
  for (const { width, height, scale, cell, visible } of scores) {
    assert.ok(
      required.delete([width, height, scale, cell].join("/")),
      "duplicate or unexpected result " + cell,
    );
    assert.ok(visible > 8, cell);
  }
  assert.equal(required.size, 0, "incomplete layer evidence");
  const wanted = targets.map(({ cell }) => cell);
  const shown = new Map(wanted.map((cell) => [cell, { shown: "modes (both widths and scales)" }]));
  return hostFindings({ wanted, equal: [], unequal: [], shown });
}

// Pin only the host inputs read by this comparison. The SDK produced both
// windows. The GPUI pictures and models in the original archive are not inputs.
function inputs() {
  const hashes: Record<string, string> = {};
  for (const [w, h] of sizes) {
    const pictures = scales.flatMap((s) => [`modes-${s}.png`, `omitted-${s}.png`]);
    for (const name of ["cases.json", "facts.jsonl", ...pictures]) {
      const file = `${captures}/${w}x${h}/native/${name}`;
      hashes[file] = createHash("sha256")
        .update(fs.readFileSync(path.join(repoRoot, file)))
        .digest("hex");
    }
  }
  return hashes;
}

type Measurement = Score & { changed: number; maxRGB: number; controlMaxRGB: number };
type RecordFile = { check: string; inputs: Record<string, string>; scores: Measurement[] };

export function checkLedger(record: RecordFile, ledger = readProofs()) {
  assert.equal(record.check, check);
  assert.deepEqual(record.inputs, inputs());
  assert.deepEqual(ledger.hosts[host], entry);
  const names = Object.keys(ledger.hosts).filter((key) => ledger.hosts[key].host === host);
  assert.deepEqual(names, [host]);
  for (const { changed, visible, maxRGB, controlMaxRGB } of record.scores) {
    assert.ok(Number.isSafeInteger(changed) && changed > 0);
    assert.ok(Number.isSafeInteger(visible) && visible > 8);
    for (const n of [maxRGB, controlMaxRGB]) assert.ok(Number.isInteger(n) && n >= 0 && n <= 2);
  }
  const expected = Object.entries(findings(record.scores)).map(([cell, note]) => [
    host + " " + cell,
    note,
  ]);
  const actual = Object.entries(ledger.cells).filter(([key]) => key.startsWith(host + " "));
  assert.deepEqual(Object.fromEntries(actual), Object.fromEntries(expected));
}

async function checkSize(out: string, width: number, height: number) {
  const size = width + "x" + height;
  const native = path.join(archive, size, "native");
  const { model, boxes, omissions } = measuredScene(native, width, height);
  const jobs: string[] = [];
  const dir = path.join(out, size);
  fs.mkdirSync(dir);
  for (const { id, model: input } of [{ id: "modes", model }, ...omissions]) {
    const file = path.join(dir, id + ".json");
    fs.writeFileSync(file, JSON.stringify(input));
    for (const scale of scales) {
      const png = path.join(dir, id + "-" + scale + ".png");
      jobs.push([file, png, width, height, scale, 1].join("\t"));
    }
  }
  const list = path.join(dir, "jobs.tsv");
  fs.writeFileSync(list, jobs.join("\n") + "\n");
  await drawInDui(list);
  return scales.flatMap((scale) => {
    const draw = (id: string) => {
      const file = path.join(dir, id + "-" + scale + ".png");
      checkReport(JSON.parse(fs.readFileSync(file + ".json", "utf8")), boxes);
      return readPng(file);
    };
    const reference = (id: string) => readPng(path.join(native, id + "-" + scale + ".png"));
    const compare = compareScene(
      reference("modes"),
      reference("omitted"),
      draw("modes"),
      boxes.root,
      scale,
    );
    return omissions.map(({ id, cell }) => {
      const result = compare(draw(id), boxes[id]);
      return { width, height, scale, cell, ...result };
    });
  });
}

export async function checkFlutterLayers() {
  for (const flag of ["--seed", "--look", "--color", "--pixels", "--near", "--scale"]) {
    if (process.argv.includes(flag))
      throw new Error(host + " uses fixed comparison settings, remove " + flag);
  }
  if (option("--filter", "modes") !== "modes") throw new Error("expected --filter modes");
  const base = optionPath("--out", path.join(adapterRoot, "target/platform-pictures", host));
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(path.join(base, "run-"));
  const given = option("--proofs");
  const proof = path.resolve(
    given && !given.startsWith("--") ? given : path.join(out, "proofs.json"),
  );
  const json = optionPath("--json", path.join(out, "scores.json"));
  // Refuse stale or shared files. Publishing evidence is a separate review step.
  for (const file of [proof, json]) {
    if (file === proofsPath || fs.existsSync(file))
      throw new Error("expected a new output file: " + file);
  }
  assert.notEqual(proof, json);
  const previous = process.env.DUI_DRAW_BOXES;
  const scores: Measurement[] = [];
  try {
    process.env.DUI_DRAW_BOXES = "1";
    for (const [w, h] of sizes) scores.push(...(await checkSize(out, w, h)));
  } finally {
    if (previous === undefined) delete process.env.DUI_DRAW_BOXES;
    else process.env.DUI_DRAW_BOXES = previous;
  }
  const cells = findings(scores);
  const record = { check, inputs: inputs(), scores };
  if (process.argv.includes("--check-ledger")) {
    const saved = JSON.parse(fs.readFileSync(path.join(archive, "attribution.json"), "utf8"));
    checkLedger(saved);
    assert.deepEqual(record, saved, "Flutter layer measurements changed");
  }
  fs.writeFileSync(path.join(out, "attribution.json"), JSON.stringify(record, null, 2) + "\n", {
    flag: "wx",
  });
  fs.writeFileSync(json, JSON.stringify(scores, null, 2) + "\n", { flag: "wx" });
  const staged = path.join(out, "proofs.json");
  writeHostProofs(host, entry, cells, staged);
  if (proof !== staged) fs.copyFileSync(staged, proof, fs.constants.COPYFILE_EXCL);
  console.log(
    host +
      ": " +
      Object.keys(cells).length +
      " cells, " +
      scores.length +
      " individual omissions verified",
    json,
    proof,
  );
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  await checkFlutterLayers();
