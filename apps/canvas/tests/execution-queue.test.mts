import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as tick } from "node:timers/promises";
import { executionQueue, pollDelay } from "../src/features/model/executionQueue.ts";

test("a thousand jobs retain only four reservations, including between polls", async () => {
  const schedule = executionQueue(4);
  const started: number[] = [];
  const release: (() => void)[] = [];
  let selected = -1;
  for (let i = 0; i < 1000; i++) {
    const controller = new AbortController();
    schedule({
      signal: controller.signal,
      selected: () => i === selected,
      run: async () => {
        started.push(i);
        await new Promise<void>((done) => {
          release[i] = done;
        });
      },
    });
    if (i === 4) controller.abort();
  }
  await tick();
  assert.deepEqual(started, [0, 1, 2, 3]);
  selected = 999;
  release[1]();
  await tick();
  assert.deepEqual(started, [0, 1, 2, 3, 999]);
  selected = -1;
  release[2]();
  await tick();
  assert.deepEqual(started, [0, 1, 2, 3, 999, 5]);
  for (let i = 0; i < 999; i++) {
    const job = started[i];
    if (job !== 1 && job !== 2) release[job]();
    await tick();
  }
  assert.equal(new Set(started).size, 999);
  assert.equal(started.length, 999);
});

test("an aborted delay and a failed job both allow the next reservation", async () => {
  for (const invalid of [0, -1, 1.5, Infinity]) assert.throws(() => executionQueue(invalid));
  const schedule = executionQueue(1);
  const stop = new AbortController();
  const started: number[] = [];
  const selected = () => false;
  schedule({
    signal: stop.signal,
    selected,
    run: async () => {
      started.push(1);
      await pollDelay(stop.signal, 60000);
    },
  });
  schedule({
    signal: new AbortController().signal,
    selected,
    run: async () => {
      started.push(2);
      throw Error("failed");
    },
  });
  schedule({
    signal: new AbortController().signal,
    selected,
    run: async () => {
      started.push(3);
      await pollDelay(stop.signal, 60000);
    },
  });
  assert.deepEqual(started, [1]);
  stop.abort();
  schedule({
    signal: stop.signal,
    selected,
    run: async () => {
      started.push(4);
    },
  });
  await tick();
  assert.deepEqual(started, [1, 2, 3]);
});
