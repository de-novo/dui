import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { repoRoot } from "./chrome-models.mjs";
import { checkLedger, verifyCompose, variant } from "./metric-lengths/compose.mjs";
import { readProofs } from "./platform-proofs.mjs";
import { restored, samePicture } from "./metric-lengths/proof.mts";
const read = (file) =>
  readFileSync(join(repoRoot, ".github/pr-evidence/compose-style-controls/results", file), "utf8");
const reference = JSON.parse(read("replay.json"));
// Synthetic branch results for mutation tests. Publication requires an actual
// draw for each branch, always checked against both original SDK doses.
reference.clamps = reference.scores
  .filter((r) => r.series === "device" && r.property.startsWith("listMarker"))
  .map(({ width, height, scale, property, changes }) => ({
    width,
    height,
    scale,
    property,
    wrongDoseMarks: changes[0],
    trials: [5, 10].flatMap((px) =>
      [
        { branch: "low", operands: [px, px - 1, px + 1] },
        { branch: "middle", operands: [px - 1, px, px + 1] },
        { branch: "high", operands: [px - 1, px + 1, px] },
      ].map((row) => ({ ...row, px, marker: [23 - px, property === "listMarkerGap" ? 5 : px] })),
    ),
  }));
const checks = read("controls.tsv");
const verify = (change) => {
  const data = structuredClone(reference);
  change(data);
  assert.throws(() => verifyCompose(data, checks));
};
test("only full equivalences with independent native controls can register", () => {
  const proof = verifyCompose(reference, checks);
  assert.equal(Object.keys(proof.findings).length, 92);
  for (const [cell, note] of Object.entries(proof.findings)) {
    assert.match(note, /^same picture as the proven /);
    assert.ok(!reference.remaining.includes(cell));
    assert.equal(Object.keys(proof.series["compose-styles " + cell]).length, 4);
  }
  assert.throws(() => verifyCompose(reference, checks.replace("equal", "near")));
  verify((d) => d.rows.shift());
  verify((d) => d.rows.push(d.rows[0]));
  verify((d) => d.scores.shift());
  verify((d) => d.failures.pop());
  verify((d) => (d.scores[0].omission = 8));
  verify((d) => (d.scores[0].changes[1] = 0));
  verify((d) => (d.scores[0].hostChanges[0] = 0));
  verify((d) => (d.rows[0].basis += 1));
  verify((d) => (d.rows[0].values[1].value += 0.1));
  verify((d) => (d.rows[0].cell = "style.listMarkerSize=length:ch"));
});
test("checks reject missing or altered mandatory views and invented direct observations", () => {
  const proof = verifyCompose(reference, checks);
  const entry = { ...readProofs().hosts["compose-styles"], options: ["--metric-lengths"] };
  const cells = Object.fromEntries(
    Object.entries(proof.findings).map(([k, v]) => [variant + " " + k, v]),
  );
  const source = { hosts: { [variant]: entry }, cells, series: proof.series };
  checkLedger(source, proof);
  const id = Object.keys(cells)[0];
  const key = Object.keys(proof.series)[0];
  for (const mutate of [
    (l) => delete l.series[key]["390x844@1x"],
    (l) => (l.series[key]["1440x920@2x"] = "near"),
    (l) => (l.cells[id] = "shown in style.bullets_default (light)"),
    (l) => delete l.cells[id],
    (l) => (l.cells[variant + " style.listMarkerGap=auto"] = "shown in x"),
  ]) {
    const copy = structuredClone(source);
    mutate(copy);
    assert.throws(() => checkLedger(copy, proof));
  }
});
test("one subpixel, font measure, line, channel or pixel invalidates a replay", () => {
  const data = {
    open: [],
    unresolved: [],
    unrenderable: [],
    boxes: [{ id: "a", x: 3, width: 5 }],
    texts: [{ y: 8 }],
    fontUnits: { a: { ch: 9 } },
  };
  for (const mutate of [
    (r) => (r.boxes[0].width += 1e-12),
    (r) => (r.boxes[0].x += 1e-12),
    (r) => (r.texts[0].y += 1e-12),
    (r) => (r.fontUnits.a.ch += 1e-12),
    (r) => r.open.push("glyph"),
  ]) {
    const copy = structuredClone(data);
    mutate(copy);
    assert.throws(() => restored(data, copy));
  }
  const png = { width: 1, height: 1, channels: 4, pixels: Buffer.alloc(4) };
  assert.throws(() => samePicture(png, { ...png, pixels: Buffer.from([0, 0, 0, 1]) }));
  assert.throws(() => samePicture(png, { ...png, channels: 3 }));
});

test("both marker clamps require three different branches at each SDK dose", () => {
  verify((d) => delete d.clamps);
  verify((d) => d.clamps.pop());
  verify((d) => d.clamps[0].trials.pop());
  verify((d) => (d.clamps[0].wrongDoseMarks = 0));
  verify((d) => (d.clamps[0].trials[0].operands = [5, 5, 5]));
  verify((d) => (d.clamps[0].trials[0].operands = [6, 1, 7]));
  verify((d) => (d.clamps[0].trials[1].operands = [5, 5, 7]));
  verify((d) => (d.clamps[0].trials[5].operands = [1, 10, 11]));
  verify((d) => (d.clamps[1].trials[3].marker[1] += 1e-12));
  verify((d) => (d.clamps[1].trials[3].marker[0] += 1));
});
