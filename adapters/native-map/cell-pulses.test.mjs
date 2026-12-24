import assert from "node:assert/strict";
import { test } from "node:test";
import { cellPulseActions, bounced } from "./cell-pulses.mjs";

const numbers = (action, value, rule) => {
  const found = { numbers: {} };
  return cellPulseActions[action](found, value, { rule }) === false ? false : found.numbers;
};

test("a block goes to the end in twelve pulses and back in twelve more", () => {
  assert.deepEqual(
    [0, 3, 12, 15, 24, 30].map((pulse) => bounced(pulse, 12)),
    [0, 0.25, 1, 0.75, 0, 0.5],
  );
});

test("a bar shows its value, no block, a block or the end", () => {
  const rule = { bounces: 12 };
  assert.deepEqual(numbers("bounces", -1, rule), {});
  assert.deepEqual(numbers("bounces", 0, rule), { pulsing: 1 });
  assert.deepEqual(numbers("bounces", 6, rule), { pulsing: 1, bounce: 0.5 });
  assert.deepEqual(numbers("bounces", 2147483647, rule), { complete: 1 });
  for (const value of [1.5, "3", null]) assert.equal(numbers("bounces", value, rule), false);
});

test("a wheel looks the same after a whole turn", () => {
  assert.deepEqual(
    [0, 3, 15].map((pulse) => numbers("turns", pulse, { turns: 12 })),
    [{ turn: 0 }, { turn: 0.25 }, { turn: 0.25 }],
  );
  assert.equal(numbers("turns", -1, { turns: 12 }), false);
});
