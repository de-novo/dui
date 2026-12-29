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

// Such a page would wait for ever for the thread that asks the server.
test("a page opens in a folder that is gone and ends", { timeout: 20000 }, async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script>new EventSource('/events')</script>"],
  });
  const remove = "import { rmdirSync } from 'node:fs'; rmdirSync(process.cwd());";
  const page = open(context, server.origin, true, {}, [], remove);
  assert.equal((await page.next()).follow, "opened");
  page.hangUp();
  await page.ended;
});

test("an endless page ends when its caller is gone", { timeout: 20000 }, async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script type='module' src='/endless.js'></script>"],
    "/endless.js": ["text/javascript", "for (;;);"],
  });
  const page = open(context, server.origin, true);
  while (!page.loaded().includes("/endless.js")) await new Promise((go) => setTimeout(go, 20));
  page.hangUp();
  await page.ended;
});

test("the page says that it heard the server before it takes the change in", async (context) => {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><p>1</p><script>
        new EventSource("/events").onmessage = ({ data }) => {
          document.querySelector("p").textContent = data;
        };
      </script>`,
    ],
  });
  const page = open(context, server.origin, true);
  assert.equal((await page.word()).follow, "opened");
  while ((await page.word()).follow !== "unchanged");
  server.send("2");
  assert.deepEqual(await page.word(), { follow: "queued" });
  assert.deepEqual(await page.word(), { follow: "heard" });
  assert.equal((await page.word()).follow, "changed");
});

test("the page says when it listens, after what it loaded and before what it hears", async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script>new EventSource('/events')</script>"],
  });
  const page = open(context, server.origin, true);
  const words = [await page.word(), await page.word(), await page.word(), await page.word()];
  assert.deepEqual(
    words.map((fact) => fact.follow),
    ["opened", "heard", "listens", "unchanged"],
  );
  server.send("2");
  assert.equal((await page.word()).follow, "queued");
  assert.equal((await page.word()).follow, "heard");
  assert.equal((await page.word()).follow, "unchanged", "it listens already");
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

for (const [kind, change] of [
  ["CSSOM", "document.styleSheets[0].insertRule('p { color: red; }')"],
  ["control", "document.querySelector('input').value = 'new'"],
]) {
  test(`a ${kind} write without a DOM mutation publishes a picture`, async (context) => {
    const server = await serve(context, {
      "/": [
        "text/html",
        `<!doctype html><style>p { display:block }</style><p>text</p><input><script>
        new EventSource('/events').onmessage = () => { ${change}; };
      </script>`,
      ],
    });
    const page = open(context, server.origin, true);
    assert.equal((await page.next()).follow, "opened");
    assert.equal((await page.next()).follow, "unchanged");
    server.send("save");
    const fact = await page.next();
    assert.equal(fact.follow, "changed");
    const result = page.result(fact.result);
    if (kind === "CSSOM") assert.match(JSON.stringify(result.stylesheets), /color: red/);
    else assert.match(JSON.stringify(result.tree), /"new"/);
  });
}
