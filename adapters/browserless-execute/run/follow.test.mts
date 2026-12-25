// A followed page ends with the process that reads what it says, which also has to know what a page
// loaded that never comes to rest.
import assert from "node:assert/strict";
import { test } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

test("the page ends when its caller is gone", async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script>new EventSource('/events')</script>"],
  });
  const page = open(context, server.origin, true);
  await page.next();
  page.hangUp();
  await page.ended;
});

test("what an endless page loaded is known while it computes", async (context) => {
  const script = "text/javascript";
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script type='module' src='/main.js'></script>"],
    "/main.js": [script, "import '/endless.js';"],
    "/endless.js": [script, "for (;;);"],
  });
  const page = open(context, server.origin, true);
  const next = page.next().catch(() => null);
  while (!page.loaded().includes("/endless.js")) {
    const said = await Promise.race([next, new Promise((go) => setTimeout(go, 50, "nothing"))]);
    assert.equal(said, "nothing", "it never comes to rest");
  }
  assert.ok(page.loaded().includes("/main.js"));
});
