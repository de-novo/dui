import fs from "node:fs";
import { tmpdir } from "node:os";
import assert from "node:assert/strict";
import { join } from "node:path";
import { test } from "node:test";
import { repoRoot } from "./chrome-models.mjs";
import { key, publish } from "./metric-lengths/ledger.mts";
import { controlInputs, groups, steps } from "./metric-lengths/groups.mts";
import { summarize } from "./metric-lengths.mts";
import { family, inputs, read, wrongFace } from "./metric-lengths/flutter.mts";
import {
  alternatives,
  effect,
  restored,
  samePicture,
  units,
  type Report,
} from "./metric-lengths/proof.mts";
import { readProofs, cellUses, sameLength } from "./platform-proofs.mjs";
import { readPng } from "./png.mjs";

const archive = join(repoRoot, ".github/pr-evidence/flutter-metric-lengths");
const native = join(archive, "390x844/native");
const { given } = inputs(native);
// This test fixture contains the font measurements of the GPUI control.
// The checker obtains fresh measurements from each draw-models invocation.
const report: Report = {
  fontUnits: read(join(archive, "font-units.json")),
  boxes: read(join(native, "given.boxes.json")).map(
    ([x, y, width, height]: number[], index: number) => ({
      id: ["case", "case.0", "case.0.0"][index],
      x,
      y,
      width,
      height,
    }),
  ),
  texts: [],
  open: [],
  unresolved: [],
  unrenderable: [],
};

test("each element or root unit changes only the chosen SDK length", () => {
  for (const p of ["widthStep", "heightStep"]) {
    const variants = alternatives(given, p, report, family);
    assert.equal(variants.length, 10);
    for (const { tree, unit, cell, value, basis, original } of variants) {
      const expected = structuredClone(given);
      const selected = expected.children[0].style.find((d) => d.property === p);
      assert.ok(selected);
      assert.equal(Math.fround(value * basis), original.value);
      selected.value = { ...selected.value, value, unit };
      assert.deepEqual(tree, expected);
      assert.ok(cellUses(tree).has(cell));
      assert.equal(sameLength(original, "length:" + unit, {}), undefined);
    }
  }
});

test("no guessed units for a missing, mismatched or incomplete measurement", () => {
  for (const id of ["case", "case.0"]) {
    const copy = structuredClone(report);
    delete copy.fontUnits[id];
    assert.throws(() => alternatives(given, "widthStep", copy, family));
    for (const key of ["family", "size", ...units]) {
      const broken = structuredClone(report);
      Object.assign(broken.fontUnits[id], { [key]: key === "family" ? "Roboto Mono" : 0 });
      assert.throws(() => alternatives(given, "widthStep", broken, family));
    }
  }
  const swapped = structuredClone(report);
  const own = swapped.fontUnits["case.0"];
  assert.ok(!("unavailable" in own));
  own.rch = own.ch;
  assert.throws(() => alternatives(given, "widthStep", swapped, family), /wrong root/);
  assert.throws(() => alternatives(wrongFace(given, "Roboto Mono"), "widthStep", report, family));
});

test("skip ambiguous, zero, context-changing and unresolved values", () => {
  const altered = structuredClone(given);
  const step = altered.children[0].style.find((d) => d.property === "widthStep");
  assert.ok(step);
  step.value.value = 0;
  assert.throws(() => alternatives(altered, "widthStep", report, family));
  assert.throws(() => alternatives(given, "fontSize", report, family));
  assert.throws(() =>
    alternatives({ ...given, unresolvedStyle: [{}] }, "widthStep", report, family),
  );
  const repeated = structuredClone(given);
  repeated.style.push(step);
  assert.throws(() => alternatives(repeated, "widthStep", report, family), /ambiguous/);
});

test("a pixel match cannot mask layout drift, a placeholder or an invisible control", () => {
  const shifted = structuredClone(report);
  shifted.boxes[1].x += 1;
  assert.throws(() => restored(report, shifted));
  for (const key of ["open", "unresolved", "unrenderable"]) {
    assert.throws(() => restored(report, { ...report, [key]: ["gap"] }));
  }
  const image = readPng(join(native, "given-1.png"));
  const other = readPng(join(native, "otherWidth-1.png"));
  assert.throws(() => samePicture(image, other));
  assert.throws(() => effect(image, image));
  assert.ok(effect(image, other) > 8);
  assert.throws(() => summarize([]), /incomplete proof/);
});

test("all four configurations must prove equivalence without claiming a direct finding", () => {
  const rows = read(join(archive, "scores.json"));
  const cells = summarize(rows);
  assert.equal(Object.keys(cells).length, 90);
  assert.throws(() => summarize(rows.slice(1)), /incomplete/);
  assert.throws(() => summarize([...rows, rows[0]]), /duplicate/);
  for (const invalid of [
    { omission: 8 },
    { difference: 8 },
    { basis: 0 },
    { changed: rows[0].value },
    { finding: "shown in a host" },
    { finding: "same picture as the proven unrelated (dark) with 50 dp" },
  ]) {
    assert.throws(() => summarize([{ ...rows[0], ...invalid }, ...rows.slice(1)]));
  }
});

test("the metric host imports only equivalent gaps and preserves unrelated findings", () => {
  const directory = fs.mkdtempSync(join(tmpdir(), "metric-proof-"));
  try {
    const file = join(directory, "verdicts.json");
    const cells = summarize(read(join(archive, "scores.json")));
    const existing = readProofs();
    fs.writeFileSync(file, JSON.stringify(existing));
    publish(file, cells);
    const result = readProofs(file);
    assert.deepEqual(result, existing);
    assert.equal(result.hosts[key].host, "flutter-styles");
    assert.deepEqual(result.hosts[key].options, ["--metric-lengths"]);
    const others = (data: typeof existing) =>
      Object.entries(data.cells).filter(([k]) => !k.startsWith(key + " "));
    assert.deepEqual(others(result), others(existing));
    assert.deepEqual(
      Object.keys(result.cells)
        .filter((k) => k.startsWith(key + " "))
        .sort(),
      Object.keys(cells)
        .map((cell) => key + " " + cell)
        .sort(),
    );
    for (const [cell, finding] of Object.entries(cells))
      assert.equal(result.cells[key + " " + cell], finding);
    assert.throws(() =>
      publish(file, { "style.widthStep=length:ch": "shown in style.size_steps-material3 (dark)" }),
    );
    assert.throws(() => publish(file, { "style.width=length:px": Object.values(cells)[0] }));
    assert.throws(
      () => publish(file, { "style.widthStep=length:ch": cells["style.widthStep=length:ch"] }),
      /incomplete/,
    );
    assert.deepEqual(readProofs(file), result);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

test("compound SDK inputs isolate the proven value and reject simultaneous changes", () => {
  const native = join(archive, "390x844/controls");
  for (const group of groups) {
    if (group === steps) continue;
    const { trees } = controlInputs(group, native);
    for (const [property, [zero, other]] of Object.entries(group.controls)) {
      const omitted = trees["omit-" + property];
      assert.ok(!cellUses(omitted).has("style." + property + "=length:dp"));
      for (const name of [zero, other]) assert.notDeepEqual(trees[group.given], trees[name]);
    }
  }
  const caret = groups.find((g) => g.given === "caret");
  assert.ok(caret);
  const mixed = {
    ...caret,
    controls: { caretOffsetX: ["caretNoX", "caretOtherY"] as [string, string] },
  };
  assert.throws(() => controlInputs(mixed, native));
  const root = controlInputs(caret, native).trees.caret;
  assert.throws(() => alternatives(root, "caretHeight", report, family), /needs one caretHeight/);
});
