import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { cellUses } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { checkRows, recorded, cell, baseline, redraw, target } from "./records.mts";
import { model, removal } from "./model.mts";
import { report, findings, type Score } from "./check.mts";

const rows = recorded();
const text = (file: string) => readFileSync(new URL(file, import.meta.url), "utf8");
const [fields, ...lines] = text("scores.tsv").trimEnd().split("\n");
const scores = lines.map((line) => {
  const values = line.split("\t");
  return Object.fromEntries(
    fields.split("\t").map((k, i) => [k, i < 4 ? values[i] : Number(values[i])]),
  ) as Score;
});
test("every source declaration survives conversion and removing the child keeps the exact parent", () => {
  for (const row of rows.filter(redraw)) {
    const off = rows.find((r) => r.id === baseline(row));
    assert.ok(off);
    const root = model(row).components[0].root;
    assert.ok(cellUses(root.children[0]).has(cell(row)));
    const stripped = removal(row, off).components[0].root;
    assert.deepEqual(stripped, model(off).components[0].root);
    assert.deepEqual(stripped.style, root.style);
    assert.equal(stripped.children[0].style.length, root.children[0].style.length - 1);
  }
});
test("an absent call, a nil argument and a resolved literal are distinct", () => {
  const a = rows.find((r) => r.id === "hierarchical-390-1-0-reset");
  assert.ok(a);
  const fact = a.facts.child.at(-1);
  assert.equal(fact?.value, null);
  for (const replacement of [
    [],
    [{ ...fact, value: "monochrome" }],
    [{ ...fact, value: "automatic" }],
  ]) {
    const changed = {
      ...a,
      facts: { ...a.facts, child: [...a.facts.child.slice(0, -1), ...replacement] },
    };
    assert.throws(() => checkRows(rows.map((r) => (r === a ? changed : r))));
  }
});
test("the AppKit reset requires template context and cannot prove currentcolor", () => {
  const a = rows.find((r) => r.id === "tint-390-1-1-reset");
  assert.ok(a);
  const [image, , reset] = a.facts.child;
  for (const facts of [[reset], [{ ...image, value: false }, reset]]) {
    const result = convertElement(
      facts.map((f) => ({ ...f, from: { location, text: f.path, syntax: "inline" } })),
    );
    assert.ok(result.unresolvedStyle.length);
  }
  // The generic color converter accepts the keyword. An injected string is
  // not an NSImageView argument recorded by this SDK host.
  const injected = { ...reset, value: "currentcolor" };
  const changed = { ...a, facts: { ...a.facts, child: [...a.facts.child.slice(0, -1), injected] } };
  assert.throws(() => checkRows(rows.map((r) => (r === a ? changed : r))));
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
