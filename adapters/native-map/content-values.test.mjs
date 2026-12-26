// Calls captured before moving these readers to Rust. Check ordered appends,
// partial writes before an invalid value, and intentional no-write results.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { ACTIONS } from "./content-actions.mjs";

const data = new URL("../../crates/dui-native-map/tests/content_values.jsonl", import.meta.url);
test("common content rules retain ordered writes and unresolved outcomes", () => {
  const seen = new Set();
  for (const [index, line] of readFileSync(data, "utf8").trim().split("\n").entries()) {
    const [[name, value, context, found], expected] = JSON.parse(line);
    seen.add(name);
    found.replaced = new Set(found.replaced);
    const answer = ACTIONS[name](found, value, context);
    const { children, first, states, slots, style, numbers, calendar, replaced, pick, variant, symbol } = found;
    const result = { children, first, states, slots, style, numbers, calendar, replaced: [...replaced], pick, variant, symbol };
    assert.equal(JSON.stringify([result, answer ?? null]), JSON.stringify(expected), name + " case " + (index + 1));
  }
  assert.equal(seen.size, 30);
});

test("an explicit callback result stays distinct from a missing result across the content bridge", () => {
  const found = { children: [] };
  const run = (result) => ACTIONS.through(found, true, { rule: { through: "body" }, given: { body: result } });
  assert.equal(run(undefined), false);
  assert.equal(run(null), undefined);
  const callback = () => "value";
  const location = { file: "View.kt", line: 7, column: 4, start: 98, end: 103 };
  const item = { type: "View", arguments: { callback, body: undefined }, location };
  ACTIONS.children(found, item, { rule: { children: true }, given: {} });
  assert.deepEqual(found.children, [item]);
  assert.equal(found.children[0].arguments.callback, callback);
});

test("localized entries supply slot text while retaining the source order of numbered entries", () => {
  const found = { slots: {}, numbers: {} };
  const rule = { slot: "title", words: "words", entry: "label", numbered: { deletes: ["role", "delete"] } };
  const speaker = { complete: (item) => ({ ...item, arguments: { ...item.arguments, label: "Delete" } }) };
  ACTIONS.slot(found, ["First", { type: "Item", arguments: { role: "Role.delete" } }], { rule, given: {}, speaker });
  assert.deepEqual(found, { slots: { title: ["First", "Delete"] }, numbers: { deletes: 1 } });
});
