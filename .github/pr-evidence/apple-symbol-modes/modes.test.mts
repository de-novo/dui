import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { location } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import { cellUses } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { checkRows, recorded, cell, baseline, redraw } from "./records.mts";
import { model, removal } from "./model.mts";

const rows = recorded();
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
