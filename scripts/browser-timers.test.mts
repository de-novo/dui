import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { transformSync } from "esbuild";

test("only the first timeout of a polling loop holds up capture", () => {
  const runtime = readFileSync(new URL("../adapters/browser/runtime.ts", import.meta.url), "utf8");
  let now = 0;
  const callbacks: (() => void)[] = [];
  const page = {
    performance: { now: () => now },
    setTimeout: (callback: () => void, _delay: number) => callbacks.push(callback),
  };
  const { code } = transformSync(runtime, { loader: "ts" });
  const probe: { pendingTimers(): number } = runInNewContext(
    code + "\n__duiRuntime.install({}); __duiProbe;",
    page,
  );

  function poll() {
    page.setTimeout(poll, 400);
    if (now === 1200) page.setTimeout(() => {}, 50);
  }
  poll();
  assert.equal(probe.pendingTimers(), 1);
  // Sample just after each callback, even if the browser would normally settle before 800 ms.
  for (now = 400; now <= 1200; now += 400) {
    const next = callbacks.shift();
    assert.ok(next);
    next();
    // A different callback scheduled by the poll still counts as mount work.
    assert.equal(probe.pendingTimers(), now === 1200 ? 1 : 0, `pending timers after ${now} ms`);
  }
});
