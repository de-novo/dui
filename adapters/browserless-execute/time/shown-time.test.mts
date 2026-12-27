import assert from "node:assert/strict";
import test from "node:test";
import { runWorker } from "../test-support/run-worker.mjs";
import { boundedDeadlines, restingChange, shownMoment } from "./shown-time.mts";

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

test("an offer cap preserves a finite loader's final deadline, but not an unfinished one", () => {
  const sorted = [750, 1000, 1250, 1500, 1750, 2000, 2250, 2500, 3000];
  const complete = { beyondHorizon: false, incompleteFrom: Infinity };
  assert.deepEqual(boundedDeadlines(sorted, 7, complete), {
    times: [750, 1000, 1250, 1500, 1750, 2000, 3000],
    capped: true,
  });
  for (const work of [{ ...complete, beyondHorizon: true }, { ...complete, incompleteFrom: 3500 }]) {
    assert.deepEqual(boundedDeadlines(sorted, 7, work), { times: sorted.slice(0, 7), capped: true });
    assert.equal(shownMoment(work), "settled");
  }
});

test("a completed three-second loader remains selectable after eight intermediate deadlines", () => {
  const html = `<body><p>loading</p><script>
    const target = document.querySelector("p");
    for(let i=1;i<=8;i++) setTimeout(() => target.textContent = i, 500+i*250);
    setTimeout(() => target.textContent = "ready", 3000);
  </script>`;
  for (const executionTime of [{ selection: "shown" }, { selection: "time", timeMs: 3000 }]) {
    const result = runWorker(html, { state: { executionTime } });
    assert.deepEqual(result.errors, []);
    assert.match(result.html, /<p>ready<\/p>/);
  }
});
