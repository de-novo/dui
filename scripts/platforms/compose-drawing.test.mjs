// The pictures a Compose application makes of its own drawing: the recorded commands are those
// the converter makes now, and the Compose host drew each case the same way with the
// application's own calls and with the commands (fixtures/native-drawing/compose-bitmaps.json).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { CASES, converted } from "./compose-drawing.mjs";

const recorded = JSON.parse(readFileSync(new URL("../../fixtures/native-drawing/compose-bitmaps.json", import.meta.url), "utf8"));

test("the recorded bitmaps are converted as they are now", () => {
  const now = converted();
  assert.deepEqual(Object.keys(recorded.cases), Object.keys(CASES));
  for (const [name, { facts, commands }] of Object.entries(recorded.cases)) {
    assert.deepEqual(facts, CASES[name], name);
    assert.deepEqual(commands, now[name], name);
  }
});

test("the host drew each bitmap the same with its own calls and with the converted commands", () => {
  for (const [name, { differentPixels }] of Object.entries(recorded.cases)) assert.equal(differentPixels, 0, name);
});
