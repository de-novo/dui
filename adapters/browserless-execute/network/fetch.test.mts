// What `fetch` gives a page (Fetch Standard): written answers, network errors and aborts.
import assert from "node:assert/strict";
import test from "node:test";
import { evaluateInDocument, runWorker } from "../test-support/run-worker.mjs";

const requestsOf = (script: string, state = {}) =>
  runWorker(`<!doctype html><html><body><p>first</p><script>${script}</script></body></html>`, {
    state,
  });

test("a written answer has its status, its headers and its body", () => {
  const resources = {
    "/error": {
      status: 500,
      statusText: "Internal Server Error",
      headers: { "Content-Type": "application/problem+json", "X-Request": ["a", "b"] },
      body: { title: "Broken" },
    },
    "/created": { status: 201, body: { id: 1 } },
    "/gone": { status: 204 },
    "/missing": { status: 404 },
    "/plain": { body: "text", contentType: "text/plain" },
    "https://api.example/items": { body: [] },
  };
  const read = `async (address) => {
    const response = await fetch(address);
    const { status, ok, statusText, type, url } = response;
    return { status, ok, statusText, type, path: new URL(url).pathname,
      content: response.headers.get("content-type"), extra: response.headers.get("x-request"),
      empty: response.body === null, text: await response.text() };
  }`;
  const answers = evaluateInDocument(
    `return Promise.all(${JSON.stringify(Object.keys(resources))}.map(${read}));`,
    { state: { resources } },
  );
  const answer = (path: string, status: number, rest: object) => ({
    status,
    ok: status < 300,
    statusText: "",
    type: "basic",
    path,
    content: "application/json",
    extra: null,
    empty: false,
    ...rest,
  });
  assert.deepEqual(answers, [
    answer("/error", 500, {
      statusText: "Internal Server Error",
      content: "application/problem+json",
      extra: "a, b",
      text: '{"title":"Broken"}',
    }),
    answer("/created", 201, { text: '{"id":1}' }),
    answer("/gone", 204, { content: null, empty: true, text: "" }),
    answer("/missing", 404, { content: null, empty: true, text: "" }),
    answer("/plain", 200, { content: "text/plain", text: "text" }),
    answer("/items", 200, { type: "cors", text: "[]" }),
  ]);
});

test("a HEAD request reads the headers alone, and a request without CORS reads nothing", () => {
  const result = evaluateInDocument(
    `const head = await fetch("/items", { method: "HEAD" });
    const opaque = await fetch("https://api.example/items", { mode: "no-cors" });
    return [head.status, head.headers.get("content-type"), await head.text(),
      opaque.type, opaque.status, await opaque.text()];`,
    {
      state: {
        resources: {
          "/items": { body: [1] },
          "https://api.example/items": { status: 500, body: "x" },
        },
      },
    },
  );
  assert.deepEqual(result, [200, "application/json", "", "opaque", 0, ""]);
});

test("a network error is the TypeError of the page, with no word of dui", () => {
  const report = requestsOf(
    `fetch("/items").catch((error) => {
      document.body.textContent = [error instanceof TypeError, error.message].join();
    });`,
    { resources: { "/items": "failed" } },
  );
  assert.match(report.html, /<body>true,Failed to fetch<\/body>/);
  assert.equal(report.network.failed.length, 1);
});

test("an abort rejects with its reason and takes the request out of the record", () => {
  const report = requestsOf(`
    const show = (text) => document.body.append(text + ";");
    const early = new AbortController();
    early.abort();
    fetch("/early", { signal: early.signal }).catch((error) => show("early " + error.name));
    const later = new AbortController();
    fetch("/later", { signal: later.signal }).catch((error) => show("later " + error.name));
    fetch(new Request("/request", { signal: later.signal })).catch((error) => show("request " + error.name));
    setTimeout(() => later.abort(), 100);
    const reason = new AbortController();
    fetch("/reason", { signal: reason.signal }).catch((error) => show("reason " + error));
    setTimeout(() => reason.abort("typed again"), 100);
    fetch("/kept");`);
  assert.match(report.html, /early AbortError;/);
  assert.match(report.html, /later AbortError;/);
  assert.match(report.html, /request AbortError;/);
  assert.match(report.html, /reason typed again;/);
  assert.deepEqual(
    report.network.pending.map(({ url }) => new URL(url).pathname),
    ["/kept"],
  );
});

test("a time limit of the page leaves a request that nothing answers waiting", () => {
  const report = requestsOf(`
    const late = () => { document.body.textContent = "gave up"; };
    fetch("/standard", { signal: AbortSignal.timeout(8000) }).catch(late);
    const own = new AbortController();
    setTimeout(() => own.abort(), 5000);
    fetch("/own", { signal: own.signal }).catch(late);`);
  assert.match(report.html, /<p>first<\/p>/);
  assert.equal(report.network.pending.length, 2);
});

test("requests that a page repeats and gives up leave one entry", () => {
  const report = requestsOf(`
    let rounds = 0;
    const poll = () => {
      const limit = new AbortController();
      fetch("/poll", { signal: limit.signal }).catch(() => {});
      setTimeout(() => { limit.abort(); if (++rounds < 5) poll(); }, 1000);
    };
    poll();`);
  assert.equal(report.network.pending.length, 1);
});

test("a state can let every request of the screen wait, or fail", () => {
  const script = `
    const show = (name, promise) => promise.then(
      () => document.body.append(name + " answered;"), () => document.body.append(name + " failed;"));
    show("written", fetch("/items"));
    show("unknown", fetch("/other", { method: "POST" }));
    show("shipped", fetch("/words.json"));
    const request = new XMLHttpRequest();
    request.open("GET", "/items");
    show("xhr", new Promise((resolve, reject) => { request.onload = resolve; request.onerror = reject; }));
    request.send();`;
  const run = (requests: string) =>
    runWorker(`<!doctype html><html><body><script>${script}</script></body></html>`, {
      state: { environment: { resources: { "/items": { body: [] } }, requests } },
      files: { "words.json": "{}" },
    });
  const waiting = run("waiting");
  assert.match(waiting.html, /<\/script>shipped answered;<\/body>/);
  assert.equal(waiting.network.pending.length, 3);
  const failed = run("failed");
  for (const name of ["written", "unknown", "xhr"]) {
    assert.match(failed.html, new RegExp(`${name} failed;`));
  }
  assert.match(failed.html, /shipped answered;/);
  assert.equal(failed.network.pending.length, 0);
});

test("a state that holds a written answer back wins over a built file of the same address", () => {
  const script = `
    const request = new XMLHttpRequest();
    request.open("GET", "/items.json");
    request.onload = () => document.body.append("answered");
    request.send();
    fetch("/items.json").then(() => document.body.append("answered"));`;
  const run = (requests: string) =>
    runWorker(`<!doctype html><html><body><script>${script}</script></body></html>`, {
      state: { environment: { resources: { "/items.json": { body: [] } }, requests } },
      files: { "items.json": "[]" },
    });
  for (const requests of ["waiting", "failed"]) {
    const { html, network } = run(requests);
    assert.doesNotMatch(html, /answered<\/body>/);
    const ended = requests === "waiting" ? network.pending : network.failed;
    assert.equal(ended.length, 2);
  }
});
