// No SDK, FFmpeg, native-map build or renderer. CI reads both recorded runs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  checkRows,
  recorded,
  redraw,
  target,
  baseline,
} from "../../../.github/pr-evidence/apple-symbol-modes/records.mts";
import {
  report,
  findings,
  type Score,
} from "../../../.github/pr-evidence/apple-symbol-modes/check.mts";
const rows = recorded();
const text = (file: string) =>
  readFileSync(
    new URL("../../../.github/pr-evidence/apple-symbol-modes/" + file, import.meta.url),
    "utf8",
  );
function readScores(file: string) {
  const [fields, ...lines] = text(file).trimEnd().split("\n");
  assert.equal(
    fields,
    "id\tsdk\tgpui\tremoved\tover2\tmaxRGB\tsquare\tedges\tnative\tdrawn\tjoint",
  );
  return lines.map((line) => {
    const values = line.split("\t");
    assert.equal(values.length, 11);
    for (const v of values.slice(1, 3)) assert.match(v, /^[0-9a-f]{64}$/);
    for (const v of values.slice(4)) assert.match(v, /^\d+$/);
    return Object.fromEntries(
      fields.split("\t").map((k, i) => [k, i < 4 ? values[i] : Number(values[i])]),
    ) as Score;
  });
}
const scores = readScores("scores.tsv");
test("both runs retain all controls, GPUI hashes and template negatives", () => {
  const again = readScores("repeat.tsv");
  assert.deepEqual(findings(rows, scores), findings(rows, again));
  for (const list of [scores, again]) {
    assert.deepEqual(
      list.map((r) => r.id),
      rows.map((r) => r.id),
    );
    const byId = new Map(list.map((s) => [s.id, s]));
    for (const [i, r] of rows.entries()) {
      const s = list[i];
      assert.equal(s.gpui, scores[i].gpui);
      assert.equal(s.removed, redraw(r) ? byId.get(baseline(r))?.gpui : "-");
      assert.ok(s.joint <= Math.min(s.native, s.drawn) && s.maxRGB <= 255);
      if (r.series === "tint" && r.variant === "reset")
        assert.equal(s.sdk, byId.get(r.id.replace(/reset$/, "absent"))?.sdk);
    }
  }
});
test("the isolated proof includes only the three complete natural-size series", () => {
  const proof = JSON.parse(text("proofs.json"));
  const cells = findings(rows, scores);
  assert.deepEqual(
    Object.keys(cells).sort(),
    ["automatic", "hierarchical", "monochrome"].map((m) => "style.symbolRenderingMode=" + m),
  );
  assert.deepEqual(
    proof.cells,
    Object.fromEntries(Object.entries(cells).map(([k, v]) => ["swiftui-symbols " + k, v])),
  );
  assert.equal(rows.filter(target).length, 24);
  assert.equal(rows.filter(redraw).length, 72);
});
test("a missing scale, duplicate, inconclusive omission or differing image blocks the proof", () => {
  assert.throws(() => checkRows(rows.filter((r) => r.scale === 1)));
  assert.throws(() => findings(rows, scores.slice(1)));
  assert.throws(() => findings(rows, [...scores, scores[0]]));
  for (const row of rows.filter(target)) {
    for (const change of [
      { edges: 1 },
      { square: 4 * row.scale },
      { joint: 8 },
      { removed: "wrong" },
    ])
      assert.throws(() =>
        findings(
          rows,
          scores.map((s) => (s.id === row.id ? { ...s, ...change } : s)),
        ),
      );
  }
});
test("a different or incomplete negative cannot give credit", () => {
  for (const row of rows.filter((r) => r.variant === "reset" && !target(r))) {
    const change = row.series === "monochrome" ? { drawn: 99 } : { edges: 0 };
    assert.throws(() =>
      findings(
        rows,
        scores.map((s) => (s.id === row.id ? { ...s, ...change } : s)),
      ),
    );
  }
});
test("missing geometry or an open drawing report is rejected", () => {
  const metadata = { open: [], unresolved: [], unrenderable: [], texts: [], boxes: [] };
  assert.throws(() => report(rows[0], metadata), /0 !== 2/);
  assert.throws(() => report(rows[0], { ...metadata, open: ["fallback"] }), /fallback/);
});
