// Direct reader calls frozen at 2b98f92e2. Check both the order of nested
// structures and the distinction between missing and deliberately inert.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { ANDROID_KINDS, convertAndroid, modelGap, NOTHING } from "./android-kinds.mjs";

const examples = new URL("../../crates/dui-native-map/tests/android_values.jsonl", import.meta.url);

test("Android and Compose values retain the order and result of each write", () => {
  const seen = new Set();
  for (const [i, line] of readFileSync(examples, "utf8").trim().split("\n").entries()) {
    const [kind, { value, unit, options, size, extra }, expected] = JSON.parse(line);
    const result = kind === "gap" ? modelGap(value, size) : convertAndroid(kind, value, unit, { ...options, siblings: () => extra });
    const actual = result === NOTHING ? { tag: "skip" } : result === undefined ? { tag: "unknown" } : { tag: "value", output: result };
    assert.equal(JSON.stringify(actual), JSON.stringify(expected), kind + " case " + (i + 1));
    seen.add(kind);
  }
  assert.deepEqual(seen, new Set([...ANDROID_KINDS, "gap"]));
});
