import assert from "node:assert/strict";
import fs from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { repoRoot } from "./chrome-models.mjs";
import {
  apple,
  appleLedger,
  catalyst,
  catalystLedger,
  scoresFrom,
  variant,
} from "./metric-lengths/apple.mts";
import { readProofs } from "./platform-proofs.mjs";

const text = fs.readFileSync(
  join(repoRoot, ".github/pr-evidence/apple-metrics/scores.tsv"),
  "utf8",
);
const rows = scoresFrom(text);

test("each Apple equivalence needs two restored amounts and all four distinct views", () => {
  assert.equal(rows.length, 240);
  const findings = appleLedger(rows);
  assert.equal(Object.keys(findings).length, 60);
  assert.throws(() => appleLedger(rows.slice(1)), /incomplete/);
  assert.throws(() => appleLedger(rows.filter((row) => row.scale === 1)), /incomplete/);
  assert.throws(() => appleLedger([...rows, rows[0]]), /duplicate/);
  for (const invalid of [
    { width: 1440 },
    { scale: 3 },
    { omission: 8 },
    { difference: 8 },
    { value: 0 },
    { changed: rows[0].value },
    { basis: Infinity },
    { cell: "style.opticalInsetTop=unresolved" },
    { cell: "style.width=length:ch" },
    { finding: "shown in alignment (light)" },
  ]) {
    assert.throws(() => appleLedger([{ ...rows[0], ...invalid }, ...rows.slice(1)]));
  }
  for (const [index, value] of [
    [1, "height"],
    [3, "1"],
    [4, "3"],
    [5, "8"],
    [6, "Infinity"],
  ] as const) {
    const lines = text.split("\n");
    const fields = lines[1].split("\t");
    fields[index] = value;
    lines[1] = fields.join("\t");
    assert.throws(() => scoresFrom(lines.join("\n")));
  }
});

test("publishing replaces only the scoped equivalences and their measured series", () => {
  const dir = fs.mkdtempSync(join(tmpdir(), "apple-ledger-"));
  try {
    const file = join(dir, "fixture.json");
    const original = readProofs();
    const copy = structuredClone(original);
    delete copy.hosts[variant];
    const prefix = variant + " ";
    for (const key of Object.keys(copy.cells)) {
      if (!key.startsWith(prefix)) continue;
      delete copy.cells[key];
      delete copy.series?.[apple.host + " " + key.slice(prefix.length)];
    }
    fs.writeFileSync(file, JSON.stringify(copy));
    assert.throws(() => appleLedger(rows.slice(1), file));
    assert.deepEqual(readProofs(file), copy);
    const findings = appleLedger(rows, file);
    const result = readProofs(file);
    assert.deepEqual(result, original);
    for (const cell of Object.keys(findings)) {
      assert.match(
        result.cells[prefix + cell],
        /^same picture as the proven (alignment|copies) \(light\) with \d+ dp$/,
      );
      assert.deepEqual(result.series?.[apple.host + " " + cell], {
        "1440x920@1x": "equal",
        "1440x920@2x": "equal",
        "390x844@1x": "equal",
        "390x844@2x": "equal",
      });
    }
  } finally {
    fs.rmSync(dir, { recursive: true });
  }
});

test("Mac Catalyst attributed text cannot borrow a control or publish a partial result", () => {
  const source = fs.readFileSync(
    join(repoRoot, ".github/pr-evidence/apple-text-metrics/scores.tsv"),
    "utf8",
  );
  const scores = scoresFrom(source, catalyst.groups);
  assert.equal(scores.length, 80);
  assert.throws(() => scoresFrom(source), /foreign/);
  assert.throws(() => scoresFrom(text, catalyst.groups), /foreign/);
  assert.throws(() => catalystLedger(scores.slice(1)), /incomplete/);
  assert.throws(() => catalystLedger([...scores, scores[0]]), /duplicate/);
  for (const change of [
    { basis: NaN },
    { omission: 8 },
    { difference: 8 },
    { changed: scores[0].value },
    { cell: "style.fontLeading=length:ch" },
    { scale: 3 },
    { finding: "shown in fixedGlyphAdvance (light)" },
    { basis: scores[0].basis + 1 },
    { omission: scores[0].omission + 1 },
  ])
    assert.throws(() => catalystLedger([{ ...scores[0], ...change }, ...scores.slice(1)]));
  const dir = fs.mkdtempSync(join(tmpdir(), "catalyst-ledger-"));
  try {
    const file = join(dir, "fixture.json");
    const before = readProofs();
    const variant = catalyst.host + "@metrics";
    const copy = structuredClone(before);
    delete copy.hosts[variant];
    const findings = catalystLedger(scores);
    assert.equal(Object.keys(findings).length, 20);
    for (const [cell, finding] of Object.entries(findings)) {
      assert.match(
        finding,
        /^same picture as the proven (fixedGlyphAdvance|paragraphSpacingBefore) /,
      );
      delete copy.cells[variant + " " + cell];
      delete copy.series?.[catalyst.host + " " + cell];
    }
    fs.writeFileSync(file, JSON.stringify(copy));
    assert.throws(() => catalystLedger(scores.slice(1), file));
    assert.deepEqual(readProofs(file), copy);
    catalystLedger(scores, file);
    assert.deepEqual(readProofs(file), before);
  } finally {
    fs.rmSync(dir, { recursive: true });
  }
});
