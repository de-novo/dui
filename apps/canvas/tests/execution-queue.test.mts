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

test("a newly selected card takes the spare place without cancelling background work", async () => {
  assert.throws(() => executionQueue(1, true));
  const schedule = executionQueue(4, true);
  let selected = -1;
  let reads = 0;
  const started: number[] = [];
  const release = new Map<number, () => void>();
  const controllers = Array.from({ length: 1000 }, () => new AbortController());
  for (const [id, controller] of controllers.entries()) {
    schedule({
      signal: controller.signal,
      selected: () => {
        reads++;
        return id === selected;
      },
      run: async () => {
        started.push(id);
        await new Promise<void>((done) => release.set(id, done));
      },
    });
  }
  assert.ok(reads < 2000, "ordinary registration should not scan the backlog");
  assert.deepEqual(started, [0, 1, 2]);
  selected = 999;
  schedule.reprioritize();
  schedule.reprioritize();
  assert.deepEqual(started, [0, 1, 2, 999]);
  selected = 998;
  schedule.reprioritize();
  assert.equal(started.length, 4);
  release.get(999)?.();
  await tick();
  assert.deepEqual(started, [0, 1, 2, 999, 998]);
  selected = -1;
  release.get(998)?.();
  await tick();
  assert.equal(started.length, 5);
  controllers[3].abort();
  release.get(0)?.();
  await tick();
  assert.deepEqual(started, [0, 1, 2, 999, 998, 4]);
  for (const controller of controllers) controller.abort();
  for (const done of release.values()) done();
  await tick();
  assert.equal(started.length, 6);
});
