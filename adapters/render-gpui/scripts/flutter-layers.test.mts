import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { repoRoot } from "./chrome-models.mjs";
import { checkLedger, findings } from "./flutter-layers.mts";
import { checkReport, compareScene } from "./flutter-layers/check.mts";
import { measuredScene, sceneFrom, sizes, targets, type Rect } from "./flutter-layers/source.mts";
import { cellUses, isProof, readProofs } from "./platform-proofs.mjs";

const archive = join(repoRoot, ".github/pr-evidence/flutter-layer-blend");
for (const [w, h] of sizes) {
  test(
    w + "x" + h + ": each model loses just the selected Paint declaration, including its source",
    () => {
      const { model, omissions, boxes } = measuredScene(join(archive, w + "x" + h, "native"), w, h);
      assert.equal(Object.keys(boxes).length, 107);
      assert.equal(omissions.length, 13);
      for (const { id, cell, model: variant } of omissions) {
        const expected = structuredClone(model);
        const root = expected.components[0].root;
        const tile = root.children.find((child) => child.id === id);
        const layer = tile?.children.find((child) => child.id === id + ".layer");
        assert.ok(layer);
        const index = layer.style.findIndex((d) => d.property === "blendMode");
        assert.ok(index >= 0);
        assert.deepEqual([...cellUses({ style: layer.style.splice(index, 1) })], [cell]);
        assert.deepEqual(variant, expected);
        assert.ok(cellUses(root).has("style.blendMode=normal"));
      }
    },
  );
}

test("a control that omits another fact or gives a layer the wrong mode is invalid", () => {
  const dir = join(archive, "390x844/native");
  const text = readFileSync(join(dir, "facts.jsonl"), "utf8");
  const { modes, omitted } = JSON.parse(readFileSync(join(dir, "cases.json"), "utf8"));
  assert.throws(() =>
    sceneFrom(text.replace('"value":"clear"', '"value":"dst"'), modes, omitted, 390, 844),
  );
  omitted.root.children[0].row = omitted.root.row;
  assert.throws(() => sceneFrom(text, modes, omitted, 390, 844));
});

test("no findings until each cell has all four distinct visible results", () => {
  const rows = sizes.flatMap(([width, height]) =>
    [1, 2].flatMap((scale) =>
      targets.map(({ cell }) => ({ width, height, scale, cell, visible: 9 })),
    ),
  );
  const verified = findings(rows);
  assert.equal(Object.keys(verified).length, 13);
  assert.ok(Object.values(verified).every(isProof));
  assert.ok(!Object.hasOwn(verified, "style.blendMode=plus-darker"));
  assert.throws(() => findings(rows.slice(1)), /incomplete/);
  assert.throws(() => findings([...rows, rows[1]]), /duplicate/);
  assert.throws(() => findings([{ ...rows[0], visible: 8 }, ...rows.slice(1)]));
  assert.throws(() =>
    findings([{ ...rows[0], cell: "style.blendMode=plus-darker" }, ...rows.slice(1)]),
  );
});

const screen: Rect = [0, 0, 12, 8];
const tile: Rect = [2, 1, 6, 6];
function image(red: number) {
  const pixels = new Uint8Array(12 * 8 * 4);
  for (let x = 2; x < 8; ++x) for (let y = 1; y < 7; ++y) pixels[(12 * y + x) * 4] = red;
  for (let i = 3; i < pixels.length; i += 4) pixels[i] = 255;
  return { width: 12, height: 8, channels: 4, pixels };
}

test("the omitted reference applies only within the selected tile", () => {
  const control = image(200);
  control.pixels[0] = 180;
  const compare = compareScene(image(2), control, image(0), screen, 1);
  assert.deepEqual(compare(image(198), tile), {
    changed: 36,
    visible: 36,
    maxRGB: 2,
    controlMaxRGB: 2,
  });
  assert.throws(() => compare(control, tile), /different region/);
  assert.throws(() => compare(image(0), tile), /different pixels/);
  assert.throws(() => compare(image(197), tile), /omitted layer/);
  assert.throws(() => compareScene(image(3), control, image(0), screen, 1), /full GPUI/);
  assert.throws(() => compareScene(image(0), control, image(0), screen, 2));
  const wrongAlpha = image(200);
  wrongAlpha.pixels[3] = 254;
  assert.throws(() => compare(wrongAlpha, tile), /alpha/);
});

test("a shifted effect within tolerance or an invisible effect cannot prove the style", () => {
  const tiny = image(1);
  assert.throws(() => compareScene(image(0), tiny, image(0), screen, 1)(tiny, tile), /visible/);
  const shifted = image(200);
  shifted.pixels[4 * (12 + 2)] = 0;
  const actual = image(200);
  actual.pixels[4 * (12 + 2)] = 1;
  assert.throws(
    () => compareScene(image(0), shifted, image(0), screen, 1)(actual, tile),
    /different pixels/,
  );
});

test("every measured box must appear exactly once with no rendering diagnostics", () => {
  const box = { id: "root", x: 0, y: 0, width: 12, height: 8 };
  const report = { open: [], unrenderable: [], unresolved: [], boxes: [box] };
  const boxes = { root: screen };
  checkReport(report, boxes);
  assert.throws(() => checkReport({ ...report, boxes: [] }, boxes));
  assert.throws(() => checkReport({ ...report, boxes: [box, box] }, boxes));
  assert.throws(() => checkReport({ ...report, boxes: [{ ...box, x: 1 }] }, boxes));
  for (const key of ["open", "unrenderable", "unresolved"]) {
    assert.throws(() => checkReport({ ...report, [key]: ["blendMode"] }, boxes));
  }
});

test("the host ledger records exactly the replayed direct layer findings", () => {
  const record = JSON.parse(readFileSync(join(archive, "attribution.json"), "utf8"));
  const ledger = readProofs();
  checkLedger(record, ledger);
  assert.equal(record.scores.length, 52);
  assert.equal(Object.keys(record.inputs).length, 12);
  const key = "flutter-layers " + targets[0].cell;
  for (const note of ["same picture as the proven modes", "no visible effect in modes"]) {
    assert.throws(() =>
      checkLedger(record, { ...ledger, cells: { ...ledger.cells, [key]: note } }),
    );
  }
  const extra = "flutter-layers style.blendMode=plus-darker";
  assert.throws(() =>
    checkLedger(record, { ...ledger, cells: { ...ledger.cells, [extra]: ledger.cells[key] } }),
  );
  const variant = { ...ledger.hosts, other: ledger.hosts["flutter-layers"] };
  assert.throws(() => checkLedger(record, { ...ledger, hosts: variant }));
  assert.throws(() => checkLedger({ ...record, check: "wrong command" }));
  assert.throws(() => checkLedger({ ...record, inputs: {} }));
  assert.throws(() => checkLedger({ ...record, scores: record.scores.slice(1) }));
  for (const invalid of [{ changed: 0 }, { visible: 8 }, { maxRGB: 3 }, { controlMaxRGB: 3 }]) {
    const copy = structuredClone(record);
    Object.assign(copy.scores[0], invalid);
    assert.throws(() => checkLedger(copy));
  }
});

test("Flutter comparisons leave the web failures and GPUI eligibility unchanged", () => {
  const read = (file: string) => JSON.parse(readFileSync(join(repoRoot, file), "utf8"));
  const web = read("rules/render/web.json").cells;
  const gpui = read("rules/render/gpui.json").cells;
  const matrix = read("rules/support-matrix.v1.json");
  const row = matrix.modelProperties.find((r: { property: string }) => r.property === "blendMode");
  assert.deepEqual(row.hostComparisons.Flutter, {
    direct: 13,
    equivalent: 0,
    noVisibleEffect: 0,
    unequal: 0,
  });
  for (const { cell } of [...targets, { cell: "style.blendMode=plus-darker" }]) {
    const source = web.find((r: { cell: string }) => r.cell === cell);
    assert.equal(source.status, "unsupported");
    assert.equal(source.reason, "assertion-failed");
    assert.equal(source.check, "npm --prefix adapters/render-web run check -- --cell " + cell);
    assert.deepEqual(
      gpui.find((r: { cell: string }) => r.cell === cell),
      {
        cell,
        status: "unsupported",
        reason: "no-official-renderer-proof",
        detail:
          "the web renderer's picture of this value differs from Chrome's own drawing, so Chrome's picture of the model proves nothing",
      },
    );
  }
});
