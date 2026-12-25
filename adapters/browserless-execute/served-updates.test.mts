// What a running server is asked for after it has said that something changed, and what never.
import assert from "node:assert/strict";
import http from "node:http";
import type { AddressInfo } from "node:net";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open, serve } from "./test-support/served-page.mts";

/** A page whose script at /assets/main.js runs `take(data)` for each message of the server. */
async function follow(context: TestContext, take: string, files = {}, state = {}) {
  const all: Record<string, [string, string]> = {
    "/": [
      "text/html",
      '<!doctype html><p>first</p><script type="module" src="/assets/main.js"></script>',
    ],
    "/assets/main.js": [
      "text/javascript",
      `
      const show = (text) => { document.querySelector('p').textContent = text; };
      const take = async (data) => { ${take} };
      new EventSource('/events').onmessage = ({ data }) => { take(data).catch((error) => show(error.name)); };`,
    ],
    ...files,
  };
  const server = await serve(context, all);
  const page = open(context, server.origin, true, state);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged", "the stream opened");
  const start = server.asked.length;
  return {
    files: all,
    server,
    /** Sends a message; gives the shown text, the evidence, and what the server was asked for then. */
    async send(data: string) {
      const before = server.asked.length;
      server.send(data);
      const fact = await page.next();
      const result = fact.result ? page.result(fact.result) : null;
      return {
        shown: /<p>(.*?)<\/p>/.exec(result?.html)?.[1],
        result,
        asked: server.asked.slice(before),
      };
    },
    start,
  };
}

test("the change itself comes from the server, with the headers of the page only", async (context) => {
  const page = await follow(
    context,
    `
    const digest = await crypto.subtle.digest('SHA-256', new Uint8Array(4));
    const near = await fetch('/assets/update.json?v=' + digest.byteLength);
    const own = await fetch('/?part=1', { headers: { 'x-part': '1', cookie: 'session=1' } });
    show((await near.json()).word + ' ' + await own.text());`,
    {
      "/assets/update.json?v=32": ["application/json", '{"word":"new"}'],
      "/?part=1": ["text/plain", "content"],
    },
  );
  const { shown, result, asked } = await page.send("go");
  assert.equal(shown, "new content");
  assert.deepEqual(asked, ["/assets/update.json?v=32", "/?part=1"]);
  const { headers } = page.server.requests.at(-1)!;
  assert.equal(headers["x-part"], "1");
  assert.equal(headers.cookie, undefined);
  const evidence = result.network.answered.filter(
    (entry: { source: string; type: string }) =>
      entry.source === "local-server" && entry.type === "fetch",
  );
  assert.deepEqual(
    evidence.map((entry: { url: string }) => new URL(entry.url).pathname),
    ["/assets/update.json", "/"],
  );
});

test("the data of the application is never asked for", async (context) => {
  const other = http.createServer((_, response) => {
    response.end("other");
  });
  await new Promise<void>((resolve) => {
    other.listen(0, "127.0.0.1", resolve);
  });
  context.after(() => {
    other.close();
  });
  const elsewhere = `http://127.0.0.1:${(other.address() as AddressInfo).port}/assets/x.json`;
  let reached = 0;
  other.on("request", () => {
    reached += 1;
  });
  const page = await follow(
    context,
    `
    fetch('/api/users');
    fetch('/assets/save', { method: 'POST', body: '1' });
    fetch('${elsewhere}');
    setTimeout(() => fetch('/assets/later.json'));
    const request = new XMLHttpRequest(); request.open('GET', '/assets/xhr.json'); request.send();
    show('sent');`,
  );
  const { shown, asked, result } = await page.send("go");
  assert.equal(shown, "sent");
  assert.deepEqual(asked, []);
  assert.equal(reached, 0);
  const pending = result.network.pending.map(
    (entry: { url: string }) => new URL(entry.url).pathname,
  );
  for (const path of [
    "/api/users",
    "/assets/save",
    "/assets/x.json",
    "/assets/later.json",
    "/assets/xhr.json",
  ]) {
    assert.ok(pending.includes(path), `${path} stays open`);
  }
});

test("a declared answer wins over the server", async (context) => {
  const page = await follow(
    context,
    "show((await (await fetch('/assets/update.json')).json()).word);",
    {
      "/assets/update.json": ["application/json", '{"word":"server"}'],
    },
    { environment: { resources: { "/assets/update.json": { body: { word: "declared" } } } } },
  );
  const { shown, asked } = await page.send("go");
  assert.equal(shown, "declared");
  assert.deepEqual(asked, []);
});

test("a style and a script that are loaded again are asked for again", async (context) => {
  const page = await follow(
    context,
    `
    const link = Object.assign(document.createElement('link'), { rel: 'stylesheet', href: '/assets/page.css' });
    document.querySelector('link')?.remove();
    document.head.append(link);
    await new Promise((resolve) => { link.onload = resolve; });
    show(getComputedStyle(document.querySelector('p')).color);`,
    {
      "/assets/page.css": ["text/css", "p { color: rgb(1, 1, 1) }"],
    },
  );
  assert.equal((await page.send("one")).shown, "rgb(1, 1, 1)");
  page.files["/assets/page.css"] = ["text/css", "p { color: rgb(2, 2, 2) }"];
  const { shown, result } = await page.send("two");
  assert.equal(shown, "rgb(2, 2, 2)");
  assert.match(JSON.stringify(result.stylesheets), /rgb\(2, 2, 2\)/);
});

test("opening a stream does not authorize an update request", async (context) => {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><p>page</p><script>
      new EventSource('/events').onopen = () => { fetch('/?opening'); };
    </script>`,
    ],
  });
  const page = open(context, server.origin, true);
  assert.equal((await page.next()).follow, "opened");
  await page.next();
  assert.ok(!server.asked.includes("/?opening"));
});

test("a missing script gives no permission to its folder", async (context) => {
  const page = await follow(
    context,
    `
    await import('/data/missing.js').catch(() => {});
    fetch('/data/status');
    show('done');`,
  );
  const { asked } = await page.send("go");
  assert.deepEqual(asked, ["/data/missing.js"]);
});

test("each update redirect checks its path and the declared answers", async (context) => {
  const server = await serve(
    context,
    {
      "/": [
        "text/html",
        `<!doctype html><p>page</p><script>
      new EventSource('/events').onmessage = async () => {
        fetch('/?outside').catch(() => {});
        const response = await fetch('/?start');
        document.querySelector('p').textContent = await response.text();
      };
    </script>`,
      ],
      "/?end": ["text/plain", "real"],
    },
    (request, response) => {
      const to = new Map([
        ["/?start", "/?middle"],
        ["/?middle", "/?end"],
        ["/?outside", "/api/status"],
      ]).get(request.url ?? "");
      if (!to) return false;
      response.writeHead(302, { location: to }).end();
      return true;
    },
  );
  const page = open(context, server.origin, true, {
    environment: { resources: { "/?end": { body: "mock" } } },
  });
  assert.equal((await page.next()).follow, "opened");
  await page.next();
  server.send("save");
  const fact = await page.next();
  assert.equal(fact.follow, "changed");
  assert.deepEqual(
    server.asked.filter((path) => path.startsWith("/?") || path.startsWith("/api/")).sort(),
    ["/?middle", "/?outside", "/?start"],
  );
  const result = page.result(fact.result);
  assert.match(result.html, /<p>mock<\/p>/);
  assert.ok(
    result.network.answered.some(
      (entry: { url: string; source: string }) =>
        entry.url.endsWith("/?end") && entry.source === "declared",
    ),
  );
});

test("a page can animate after every save, but not without end", async (context) => {
  const page = await follow(
    context,
    `
    const start = () => document.querySelector('p').animate([{ opacity: 0 }, { opacity: 1 }], 100);
    for (let count = 0; count < Number(data); count += 1) start();
    show(data);`,
  );
  for (const count of ["300", "299", "298"]) assert.equal((await page.send(count)).shown, count);
  assert.equal((await page.send("600")).shown, "NotSupportedError");
});

test("a page that was built anew many times still shows what is mounted", async (context) => {
  const page = await follow(
    context,
    `
    for (let count = 0; count < 100; count += 1) {
      const root = Object.assign(document.createElement('main'), { textContent: data });
      document.querySelector('main')?.remove();
      document.body.append(root);
      await null;
    }
    show(data);`,
  );
  for (const save of ["1", "2", "3"]) {
    const { result } = await page.send(save);
    const present = result.mount.addedElements.filter(
      (added: { presentAtSettle: boolean }) => added.presentAtSettle,
    );
    assert.deepEqual(
      present.map((added: { tag: string }) => added.tag),
      // The text is the one that `show` puts into the paragraph of the document.
      ["main", "#text"],
      `save ${save}`,
    );
  }
});
