// When the page is opened afresh, because the modules of its updates fill the memory.
import assert from "node:assert/strict";
import { test } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

const MEGABYTE = 1024 * 1024;
const PAGE = `<!doctype html><p>0</p><script type="module" src="/first.js"></script>`;
const FIRST = `new EventSource('/events').onmessage = async ({ data }) => {
  document.querySelector('p').textContent = (await import('/' + data + '.js')).default;
};`;

test("a page that its updates have half filled is opened afresh, once it is quiet", async (context) => {
  const files: Record<string, [string, string]> = {
    "/": ["text/html", PAGE],
    "/first.js": ["text/javascript", FIRST],
  };
  const server = await serve(context, files);
  const page = open(context, server.origin, true, {}, ["--heap-cap-bytes", `${240 * MEGABYTE}`]);
  const opened = await page.next();
  assert.equal(opened.follow, "opened");
  const { capBytes, checkpoints } = page.result(opened.result).memory;
  const room = capBytes - checkpoints.at(-1).measuredBytes;
  assert.equal((await page.next()).follow, "unchanged", "the stream opened");
  // Three updates of a fifth of the room each: two are not half of it, three are.
  for (const number of [1, 2, 3]) {
    const filler = " ".repeat(Math.round(room / 5));
    files[`/${number}.js`] = ["text/javascript", `export default ${number}; //${filler}`];
    server.send(String(number));
    const fact = await page.next();
    assert.equal(fact.follow, "changed");
    assert.match(page.result(fact.result).html, new RegExp(`<p>${number}</p>`));
  }
  assert.deepEqual(await page.next(), { follow: "reload", because: "memory" });
  await page.ended;
});
