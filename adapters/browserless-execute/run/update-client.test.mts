// Which texts over the page are the server's word, and which are the application's own.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

const COVER = `const cover = (text) => {
    const box = document.createElement('div');
    box.style.cssText = 'position: fixed; inset: 0';
    box.textContent = text;
    document.body.append(box);
  };`;

/** The page of `script`, once the server said `word`. */
async function after(
  context: TestContext,
  script: string,
  word: string,
  at = "/client.js",
  type = "module",
) {
  const project = mkdtempSync(path.join(tmpdir(), "dui-project-"));
  context.after(() => rmSync(project, { recursive: true, force: true }));
  for (const file of ["src/orders.js", "node_modules/tool/client.js"]) {
    mkdirSync(path.dirname(path.join(project, file)), { recursive: true });
    writeFileSync(path.join(project, file), "");
  }
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><main></main><script type="${type}" src="${at}"></script>
      <script type="module" src="/main.js"></script>`,
    ],
    "/main.js": ["text/javascript", "document.querySelector('main').append('orders');"],
    [at]: ["text/javascript", script],
  });
  const page = open(context, server.origin, true, {}, ["--project-root", project]);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged");
  server.send(word);
  const { follow, reason, result } = await page.next();
  return { follow, reason, unproven: result && page.result(result).served.unprovenMessage };
}

const shows = (text: string) =>
  `${COVER} new EventSource('/events').onmessage = ({ data }) => cover(${text});`;

test("a dialog of a script that the developer wrote is the application's, also with the server's words", async (context) => {
  for (const [script, word, type] of [
    [shows("'Confirm order'"), "order", "module"],
    [shows("data"), "Order 17 is ready", "module"],
    [shows("data"), "Order 17 is ready", "text/javascript"],
  ]) {
    const { follow, unproven } = await after(
      context,
      script,
      word,
      "/base/src/orders.js?t=1",
      type,
    );
    assert.equal(follow, "changed", type);
    assert.equal(unproven, null);
  }
});

test("a text of an unknown script that the server did not say is drawn and not verified", async (context) => {
  const { follow, unproven } = await after(context, shows("'Confirm order'"), "order");
  assert.equal(follow, "changed");
  assert.equal(unproven, "Confirm order");
});

test("a bundle that draws the page too can show a dialog of its own", async (context) => {
  const main = "document.querySelector('main')";
  for (const [draws, type] of [
    [`${main}.after(document.createElement('ul'));`, "module"],
    [`${main}.after(document.createElement('ul'));`, "text/javascript"],
    [`${main}.innerHTML = '<ul></ul>';`, "module"],
    [`${main}.outerHTML = '<main><ul></ul></main>';`, "module"],
    [`${main}.insertAdjacentHTML('afterend', '<ul></ul>');`, "module"],
  ]) {
    const script = draws + shows("data");
    const { follow, unproven } = await after(
      context,
      script,
      "Order 17 is ready",
      "/client.js",
      type,
    );
    assert.equal(follow, "changed", `${draws} ${type}`);
    assert.equal(unproven, "Order 17 is ready");
  }
});

test("an installed client that repeats the server's words has its message held back", async (context) => {
  const word = JSON.stringify({
    type: "error",
    err: { message: "\u001b[31mmissing   bracket\u001b[39m\nin orders.js" },
  });
  const script = shows("'Failed: ' + JSON.parse(data).err.message.split('\\u001b')[1].slice(4)");
  const own = shows("'missing bracket'");
  for (const at of ["/client.js", "/node_modules/tool/client.js"]) {
    assert.equal((await after(context, own, word, at)).follow, "broken", at);
  }
  const other = await after(context, script, word);
  assert.equal(other.unproven, "Failed: missing   bracket", "a part with other words around it");
});

test("a client can repeat what failed in the page", async (context) => {
  const script = `${COVER} new EventSource('/events').onmessage = () => {
    addEventListener('error', ({ message }) => cover(message));
    addEventListener('load-orders', () => { throw new Error('orders is not a list'); });
    dispatchEvent(new Event('load-orders'));
  };`;
  const { follow, reason, unproven } = await after(context, script, "run");
  assert.equal(follow, "broken", unproven);
  assert.match(reason!, /orders is not a list/);
});
