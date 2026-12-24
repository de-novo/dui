// What a page that leaves its document tells whoever follows it.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

/** The page runs `opening` at once and every message of the server as a script. */
async function follow(context: TestContext, opening = "") {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><p>first</p><script>${opening};
      new EventSource('/events').onmessage = ({ data }) => { (0, eval)(data); };</script>`,
    ],
  });
  return { server, page: open(context, server.origin, true) };
}

for (const [script, address] of [
  ["location.href = '/next?a=1#part'", "/next?a=1#part"],
  ["location.assign('next')", "/next"],
  ["location.replace('/next')", "/next"],
  ["location.search = '?a=1'", "/?a=1"],
  ["location.reload()", undefined],
  ["location.href = location.href", undefined],
] as const) {
  test(`${script} asks for a document`, async (context) => {
    const { server, page } = await follow(context);
    assert.equal((await page.next()).follow, "opened");
    assert.equal((await page.next()).follow, "unchanged");
    server.send(script);
    const fact = await page.next();
    assert.equal(fact.follow, "reload");
    assert.equal(fact.url, address && server.origin + address);
  });
}

test("a fragment and the history stay in the document", async (context) => {
  const { server, page } = await follow(context);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged");
  server.send("location.hash = 'part'; history.pushState(null, '', '/other')");
  assert.equal((await page.next()).follow, "unchanged");
});

test("a page that sends its reader on is never shown; one that reloads itself is", async (context) => {
  const sent = await follow(context, "location.replace('/sign-in')");
  const fact = await sent.page.next();
  assert.deepEqual([fact.follow, fact.url], ["reload", `${sent.server.origin}/sign-in`]);
  const again = await follow(context, "location.reload()");
  assert.equal((await again.page.next()).follow, "opened");
  assert.equal((await again.page.next()).follow, "unchanged");
});
