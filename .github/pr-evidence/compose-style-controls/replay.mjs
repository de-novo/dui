// Re-run only after compare.mjs has expanded the pinned SDK cases in this directory.
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import fs from "node:fs";
import { drawInDui } from "../../../adapters/render-gpui/scripts/chrome-models.mjs";
import {
  ready,
  effect,
  samePicture,
  restored,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { groups, controls, measured, rewrite, complete, screens, missing } from "./controls.mjs";
const out = resolve(process.argv[2]);
const read = (file) => JSON.parse(fs.readFileSync(file));
const tests = [...groups(false), ...groups(true)];
const rows = [],
  failures = [],
  scores = [];
function attempt(key, fn) {
  try {
    return fn();
  } catch (e) {
    if (!(e instanceof assert.AssertionError)) throw e;
    failures.push({ ...key, reason: e.message.slice(0, 180) });
  }
}
function checkOfficial(dir, scale, g, verdicts, width, height) {
  const models = [],
    reports = [],
    images = [],
    native = [];
  for (const id of g.names) {
    const row = verdicts.find((r) => r.id === id && r.scene === "light");
    assert.equal(row?.verdict, "equal", id + " " + row?.verdict + " (" + row?.pixels + ")");
    const model = read(join(dir, "expanded", id + "-light.json"));
    assert.deepEqual(model.documentStyle.rootFontSize, { value: 13, unit: "px" });
    const file = join(dir, "dui", id + "-light.png");
    const report = read(file + ".json");
    ready(report);
    const image = readPng(file);
    assert.deepEqual([image.width, image.height], [width * scale, height * scale]);
    models.push(model);
    reports.push(report);
    images.push(image);
    native.push(
      readPng(join(import.meta.dirname, "native/pictures", id + "-light@" + scale + "x.png")),
    );
  }
  const roots = models.map((m) => m.components[0].root);
  const omitted = controls(roots, g);
  const hostChanges = [effect(native[0], native[1]), effect(native[0], native[2])];
  const changes = [effect(images[0], images[1]), effect(images[0], images[2])];
  return { models, roots, reports, images, omitted, hostChanges, changes };
}
async function replay(width, height, scale) {
  const dir = join(out, width + "-" + scale);
  const verdicts = read(dir + ".json");
  const jobs = [],
    checks = [];
  function add(model, root) {
    const name = join(dir, "control-" + jobs.length);
    assert.equal(model.components.length, 1);
    fs.writeFileSync(
      name + ".json",
      JSON.stringify({ ...model, components: [{ ...model.components[0], root }] }),
    );
    jobs.push([name + ".json", name + ".png", width, height, scale, scale].join("\t"));
    return () => ({ report: read(name + ".png.json"), image: readPng(name + ".png") });
  }
  for (const g of tests) {
    const key = { width, height, scale, property: g.property, fixture: g.fixture };
    const result = attempt(key, () => checkOfficial(dir, scale, g, verdicts, width, height));
    if (!result) continue;
    const { models, roots, reports, images, omitted, hostChanges, changes } = result;
    const omit = add(models[0], omitted);
    const trial = [];
    const basis = attempt(key, () =>
      g.fixture ? roots.map((root, i) => measured(root, g, reports[i])) : [],
    );
    if (basis)
      for (const form of g.forms)
        attempt({ ...key, form }, () => {
          const pair = [0, 1].map((i) => rewrite(roots[i], g, form, { width, height }, basis[i]));
          assert.notDeepEqual(pair[0].value, pair[1].value);
          const draws = pair.map(({ tree }, i) => add(models[i], tree));
          trial.push({ form, pair, draws });
        });
    checks.push(() =>
      attempt(key, () => {
        const removed = omit();
        ready(removed.report);
        const omission = effect(images[0], removed.image);
        scores.push({ ...key, hostChanges, changes, omission });
        for (const { form, pair, draws } of trial)
          attempt({ ...key, form }, () => {
            for (const [i, draw] of draws.entries()) {
              const { image, report } = draw();
              restored(reports[i], report);
              samePicture(images[i], image);
            }
            rows.push({
              ...key,
              cell: pair[0].cell,
              values: pair.map((p) => p.value),
              basis: g.fixture ? basis[0][form.slice(7)] : g.size,
            });
          });
      }),
    );
  }
  if (jobs.length) {
    const list = join(dir, "controls.tsv");
    fs.writeFileSync(list, jobs.join("\n") + "\n");
    await drawInDui(list, { plainGlyphs: true });
    for (const check of checks) check();
  }
  console.log(
    width,
    height,
    scale,
    "drawn",
    jobs.length,
    "verified so far",
    rows.length,
    "rejections",
    failures.length,
  );
}
for (const [width, height] of screens)
  for (const scale of [1, 2]) await replay(width, height, scale);
const cells = complete(rows);
const available = read("adapters/render-gpui/fixtures/platform-verdicts.json");
const report = { cells, gaps: missing(cells, available.cells), scores, failures, rows };
fs.writeFileSync(join(out, "replay.json"), JSON.stringify(report, null, 2) + "\n");
console.log(cells.length, "unique complete forms", failures.slice(0, 3));
assert.ok(cells.length > 0, "no complete forms");
