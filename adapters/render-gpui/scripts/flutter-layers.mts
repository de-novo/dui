// node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-layers
//   --out <scratch> --proofs <new-file> [--json <scores>] [--tool <draw-models>]
// The layer host always checks both sizes and both scales before reporting any cell.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { adapterRoot, drawInDui, option, repoRoot } from "./chrome-models.mjs";
import { checkReport, compareScene } from "./flutter-layers/check.mts";
import { measuredScene, sizes, targets } from "./flutter-layers/source.mts";
import { hostFindings, proofsPath, writeHostProofs } from "./platform-proofs.mjs";
import { readPng } from "./png.mjs";

const host = "flutter-layers";
const scales = [1, 2];
const source = "Flutter 3.50.4 Canvas.saveLayer at 390x844 and 1440x920, 1x and 2x";
const archive = path.join(repoRoot, ".github/pr-evidence/flutter-layer-blend");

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
  const base = path.resolve(
    option("--out", path.join(adapterRoot, "target/platform-pictures", host)),
  );
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(path.join(base, "run-"));
  const given = option("--proofs");
  const proof = path.resolve(
    given && !given.startsWith("--") ? given : path.join(out, "proofs.json"),
  );
  const json = path.resolve(option("--json", path.join(out, "scores.json")));
  // Refuse stale or shared files. Publishing evidence is a separate review step.
  for (const file of [proof, json]) {
    if (file === proofsPath || fs.existsSync(file))
      throw new Error("expected a new output file: " + file);
  }
  assert.notEqual(proof, json);
  const previous = process.env.DUI_DRAW_BOXES;
  const scores: Score[] = [];
  try {
    process.env.DUI_DRAW_BOXES = "1";
    for (const [w, h] of sizes) scores.push(...(await checkSize(out, w, h)));
  } finally {
    if (previous === undefined) delete process.env.DUI_DRAW_BOXES;
    else process.env.DUI_DRAW_BOXES = previous;
  }
  const cells = findings(scores);
  fs.writeFileSync(json, JSON.stringify(scores, null, 2) + "\n", { flag: "wx" });
  const staged = path.join(out, "proofs.json");
  writeHostProofs(host, { host, source, options: [] }, cells, staged);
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
