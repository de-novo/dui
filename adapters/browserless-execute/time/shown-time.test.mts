import assert from "node:assert/strict";
import test from "node:test";
import { restingChange } from "./shown-time.mts";

test("a page rests after a change that a longer pause follows than any before", () => {
  assert.equal(restingChange([700, 716, 764], 550, 10_000), 764);
  assert.equal(restingChange([], 550, 10_000), undefined);
  // Whatever repeats inside the horizon leaves less than one round at its end.
  for (let every = 1500; every <= 10_000; every += 500) {
    const rounds = Array.from(
      { length: Math.floor(10_000 / every) },
      (_, at) => 500 + (at + 1) * every,
    );
    assert.equal(restingChange(rounds, 500, 10_000), undefined, `${every}`);
  }
});
