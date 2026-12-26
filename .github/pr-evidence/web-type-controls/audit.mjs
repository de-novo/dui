// Recompute effects from the original full frames. Extra controls never write verdicts.
import fs from "node:fs";
import assert from "node:assert/strict";
import { join } from "node:path";
import { difference } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const [out, direct] = process.argv.slice(2);
const read = (path) => JSON.parse(fs.readFileSync(path));
const official = read(join(direct, "measurements.json")).measurements;
const results = [];
function delta(a, b) {
  assert.equal(a.width, b.width);
  assert.equal(a.height, b.height);
  let rgb = 0;
  for (let i = 0, j = 0; i < a.pixels.length; i += a.channels, j += b.channels)
    if (
      a.pixels[i] !== b.pixels[j] ||
      a.pixels[i + 1] !== b.pixels[j + 1] ||
      a.pixels[i + 2] !== b.pixels[j + 2]
    )
      rgb++;
  return { rgb, score: difference(a, b, 24).pixels };
}
for (const w of [390, 1440]) {
  const dir = join(out, String(w)),
    controls = join(dir, "controls");
  const { cells, cases, installed, fallbacks } = read(join(out, "variants-" + w, "manifest.json"));
  const measured = read(join(out, "checks-" + w + ".json"));
  const find = (file) => {
    const row = measured.find((m) => m.name === file);
    assert.ok(row, file);
    return row;
  };
  function shot(folder, side, name) {
    const path = join(folder, side, name + ".png");
    const report = read(path + ".json");
    if (side === "chrome") assert.deepEqual(report, []);
    else {
      assert.equal(report.error, undefined);
      for (const field of ["open", "unresolved", "unrenderable"])
        assert.deepEqual(report[field], [], name);
      assert.ok(report.texts.length && report.boxes.length);
    }
    const png = readPng(path);
    assert.equal(png.width, w);
    assert.equal(png.height, w === 390 ? 844 : 920);
    return { png, report };
  }
  const rows = read(join(out, "results-" + w + ".json"));
  const broader = read(join(out, "other-" + w + ".json"));
  assert.equal(rows.length, 23);
  assert.equal(broader.length, 23);
  for (const row of [...rows, ...broader]) {
    assert.ok(row.equal && !row.undrawn && !row.reported.length, row.name);
  }
  const fallback = read(join(controls, "dui", installed + ".png.json"));
  assert.ok(
    fallback.unrenderable.some(
      (issue) => issue.property === "fontPalette" && issue.reason.includes("palette"),
    ),
  );
  const mixed = {};
  for (const [id, { text, dark, light }] of Object.entries(fallbacks)) {
    const frames = [dark, light].map((file) => {
      const path = join(controls, "dui", file + ".png");
      const report = read(path + ".json");
      assert.equal(report.error, undefined, id);
      assert.deepEqual(report.unresolved, [], id);
      assert.deepEqual(report.open, [], id);
      assert.deepEqual(report.unrenderable, id === "prepared" ? [] : fallback.unrenderable, id);
      assert.equal(report.texts.map((line) => line.text).join(""), text, id);
      const font = report.boxes.flatMap((box) => box.textLines ?? [])[0].style.font;
      assert.equal(font.palette, file === dark ? "dark" : "light");
      if (id !== "installed-only") assert.match(font.family, /^dui-page-/);
      return { png: readPng(path), width: report.texts[0].width };
    });
    const [a, b] = frames;
    assert.equal(a.width, b.width, id);
    const score = delta(a.png, b.png).score;
    if (id === "installed-only") assert.equal(score, 0);
    else assert.ok(score > 8, id);
    const removed = readPng(join(controls, "dui", fallbacks.prepared.dark + ".png"));
    mixed[id] = {
      text,
      width: a.width,
      score,
      removed: delta(a.png, removed).rgb,
      warning: id !== "prepared",
      comparison: find(dark).pixels,
    };
  }
  assert.ok(
    Math.abs(mixed.mixed.width - mixed.prepared.width - mixed["installed-only"].width) < 0.01,
  );
  assert.notEqual(mixed.mixed.width, mixed["other-installed"].width);
  assert.ok(mixed.unassigned.removed > 0);
  assert.equal(mixed.selector.removed, 0);
  const evaluations = [];
  for (const { name, pixels } of rows) {
    const scores = { name, pixels };
    for (const side of ["chrome", "dui"]) {
      const input = shot(dir, side, name).png;
      const effects = {};
      for (const [control, file] of Object.entries(cells[name])) {
        const pair = find(file);
        assert.ok(pair.equal && !pair.undrawn && !pair.reported.length, name + " " + control);
        effects[control] = delta(input, shot(controls, side, file).png);
        if (control !== "absent")
          assert.ok(effects[control].score > 8, name + " " + side + " " + control);
      }
      // Removing both declarations exposes inherited or initial values.
      const defaultValue = /--(normal|auto|inherit)\.json$/.test(name);
      if (defaultValue) assert.equal(effects.absent.rgb, 0, name);
      else assert.ok(effects.absent.score > 8, name);
      scores[side] = effects;
    }
    evaluations.push(scores);
  }
  const interactions = [];
  for (const [name, file] of Object.entries(cases)) {
    const row = find(file);
    const { report } = shot(controls, "dui", file);
    const [face, context, word] = name.split("/");
    const lines = new Set(report.boxes.flatMap((b) => b.textLines ?? []).map((l) => l.line)).size;
    const reference =
      context === "wrap" &&
      official.find((m) => m.w === w && m.group === 8 && m.family === face && m.value === word);
    if (reference) assert.equal(lines, reference.lines, name);
    interactions.push({
      name,
      pixels: row.pixels,
      lines,
      ...(reference ? { sourceLines: reference.lines } : {}),
      ...(row.equal && !row.undrawn && !row.reported.length ? {} : { diagnostic: row }),
    });
  }
  assert.equal(interactions.length, 88);
  // Keep the two known differences as failures in the table. Any new
  // failure, including a different report on the accent, needs review.
  for (const { name, diagnostic } of interactions) {
    if (!diagnostic) continue;
    assert.ok(["Caps/accent/small-caps", "Caps/accent/all-small-caps"].includes(name), name);
    assert.equal(diagnostic.equal, false);
    assert.equal(diagnostic.pixels, 55);
    assert.equal(diagnostic.text, "55 pixels in 13x21 at 0,11");
    assert.deepEqual(diagnostic.reported, []);
    assert.equal(diagnostic.undrawn, undefined);
  }
  results.push({
    w,
    mixed,
    evaluations,
    interactions,
    broader,
    installedFallback: fallback.unrenderable,
  });
  console.log(
    w,
    evaluations.length,
    "cells",
    interactions.length,
    "cases",
    interactions.filter((r) => r.diagnostic).map((r) => r.name),
  );
}
fs.writeFileSync(join(out, "audit.json"), JSON.stringify(results, null, 2) + "\n");
assert.deepEqual(read(join(out, "ledger-390.json")), read(join(out, "ledger-1440.json")));
