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
import { scheduleClamps } from "./clamps.mjs";
import { coverage } from "./coverage.mjs";
import { verifyMarkers } from "./markers.mjs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  allGroups,
  bindFrame,
  targets,
  controls,
  measured,
  rewrite,
  screens,
} from "./controls.mjs";
const out = resolve(process.argv[2]);
const read = (file) => JSON.parse(fs.readFileSync(file));
const tests = allGroups();
const clamps = [];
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
  if (g.marker) verifyMarkers(g, native, reports, scale);
  const hostChanges = [effect(native[0], native[1]), effect(native[0], native[2])];
  const changes = [effect(images[0], images[1]), effect(images[0], images[2])];
  return { models, roots, reports, images, omitted, hostChanges, changes };
}
function qualify(result, g, bound) {
  for (const [i, id] of g.names.entries()) {
    const { model, name } = bound.get(id);
    const before = result.reports[i];
    const report = read(name + ".png.json");
    ready(report);
    samePicture(result.images[i], readPng(name + ".png"));
    assert.deepEqual(report.boxes, before.boxes);
    assert.deepEqual(report.texts, before.texts);
    const root = model.components[0].root;
    const basis = measured(root, g, report);
    for (const { node } of targets(root, g)) {
      const prior = before.fontUnits[node.id];
      assert.ok(prior && !prior.unavailable, prior?.unavailable ?? "missing target");
      for (const unit of ["family", "size", "ch", "ex", "cap", "ic", "lh"])
        assert.equal(basis[unit], prior[unit]);
    }
    result.models[i] = model;
    result.roots[i] = root;
    result.reports[i] = report;
  }
  result.omitted = controls(result.roots, g);
  return true;
}
async function replay(width, height, scale) {
  const dir = join(out, width + "-" + scale);
  const verdicts = read(dir + ".json");
  // A separate pass establishes the root units. Reports for the original
  // host comparison always remain intact.
  const bound = new Map();
  const probes = [];
  for (const id of new Set(tests.filter((g) => g.fixture).flatMap((g) => g.names))) {
    const model = read(join(dir, "expanded", id + "-light.json"));
    model.components[0].root = bindFrame(model.components[0].root);
    const name = join(dir, id + "-frame");
    fs.writeFileSync(name + ".json", JSON.stringify(model));
    probes.push([name + ".json", name + ".png", width, height, scale, scale].join("\t"));
    bound.set(id, { model, name });
  }
  const frames = join(dir, "frames.tsv");
  fs.writeFileSync(frames, probes.join("\n") + "\n");
  await drawInDui(frames, { plainGlyphs: true });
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
    const key = {
      width,
      height,
      scale,
      property: g.property,
      fixture: g.fixture,
      series: g.series,
    };
    const result = attempt(key, () => checkOfficial(dir, scale, g, verdicts, width, height));
    if (!result) continue;
    if (g.fixture && !attempt(key, () => qualify(result, g, bound))) continue;
    const { models, roots, reports, images, omitted, hostChanges, changes } = result;
    if (g.marker && g.series === "device") {
      const readClamps = scheduleClamps(key, g, result, add);
      checks.push(() =>
        attempt({ ...key, form: "unequal clamp" }, () => clamps.push(readClamps())),
      );
    }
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
          assert.equal(pair[0].basis, pair[1].basis);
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
              basis: pair[0].basis,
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
const report = {
  clamps,
  ...coverage(
    { rows, failures, scores },
    read("rules/render/web.json"),
    read("adapters/render-gpui/fixtures/platform-verdicts.json"),
  ),
  scores,
  failures,
  rows,
};
const { cells } = report;
fs.writeFileSync(join(out, "replay.json"), JSON.stringify(report, null, 2) + "\n");
console.log(cells.length, "unique complete forms", failures.slice(0, 3));
assert.ok(cells.length > 0, "no complete forms");
