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
