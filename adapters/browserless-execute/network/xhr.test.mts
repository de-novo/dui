// XMLHttpRequest as a page sees it (https://xhr.spec.whatwg.org/).
import assert from "node:assert/strict";
import test from "node:test";
import { evaluateInDocument, runWorker } from "../test-support/run-worker.mjs";

// `run(request)` sends; the result is every event with the state at that moment, and what is left.
const observe = `const observe = (prepare) => new Promise((resolve) => {
  const request = new XMLHttpRequest();
  const events = [];
  const types = ["loadstart", "progress", "load", "error", "abort", "timeout", "loadend"];
  request.onreadystatechange = () => events.push("state " + request.readyState);
  for (const type of types) {
    request["on" + type] = (event) => events.push(type + " " + event.loaded + "/" + event.total);
    request.upload.addEventListener(type, (event) => events.push("upload " + type + " " + event.loaded));
  }
  request.addEventListener("loadend", () => resolve([events, request]));
  prepare(request);
});`;

test("an answer passes through every state, with its status, headers and address", () => {
  const result = evaluateInDocument(
    `${observe}
    const [events, request] = await observe((request) => {
      request.open("get", "/items#part");
      request.send();
    });
    return [events, request.status, request.statusText, request.getAllResponseHeaders(),
      request.getResponseHeader("X-TOTAL"), request.getResponseHeader("none"),
      new URL(request.responseURL).pathname + new URL(request.responseURL).hash, request.responseText];`,
    {
      state: {
        resources: {
          "/items": {
            status: 422,
            statusText: "Unprocessable",
            headers: { "X-Total": "3", "Content-Length": "2" },
            body: [],
          },
        },
      },
    },
  );
  assert.deepEqual(result, [
    [
      "state 1",
      "loadstart 0/0",
      "state 2",
      "state 3",
      "progress 2/2",
      "state 4",
      "load 2/2",
      "loadend 2/2",
    ],
    422,
    "Unprocessable",
    "content-length: 2\r\ncontent-type: application/json\r\nx-total: 3\r\n",
    "3",
    null,
    "/items",
    "[]",
  ]);
});

test("a network error ends in state 4 with status 0", () => {
  const result = evaluateInDocument(
    `${observe}
    const [events, request] = await observe((request) => {
      request.open("POST", "/items");
      request.send("four");
    });
    return [events, request.readyState, request.status, request.response, request.responseURL,
      request.getAllResponseHeaders()];`,
    { state: { resources: { "/items": "failed" } } },
  );
  assert.deepEqual(result, [
    [
      "state 1",
      "loadstart 0/0",
      "upload loadstart 0",
      "state 4",
      "upload error 0",
      "upload loadend 0",
      "error 0/0",
      "loadend 0/0",
    ],
    4,
    0,
    "",
    "",
    "",
  ]);
});

test("a request in flight can be aborted, and opened again", () => {
  const report = evaluateInDocument(
    `${observe}
    let used;
    const [events] = await observe((request) => {
      used = request;
      request.open("GET", "/nothing");
      request.send();
      request.abort();
    });
    const after = used.readyState;
    const again = new Promise((resolve) => { used.onload = () => resolve(used.response); });
    used.open("GET", "/items");
    used.send();
    const idle = new XMLHttpRequest();
    idle.onabort = () => events.push("wrong");
    idle.open("GET", "/nothing");
    idle.abort();
    return [events.slice(0, 6), after, await again, idle.readyState];`,
    { state: { resources: { "/items": { body: "again" } } } },
  );
  assert.deepEqual(report, [
    ["state 1", "loadstart 0/0", "state 4", "abort 0/0", "loadend 0/0", "state 1"],
    0,
    "again",
    1,
  ]);
});

test("a request that nothing answers stays in flight, whatever its timeout", () => {
  const { html, network } = runWorker(`<!doctype html><html><body><script>
    const request = new XMLHttpRequest();
    request.open("GET", "/items");
    request.timeout = 1000;
    request.ontimeout = request.onerror = () => { document.body.textContent = "gave up"; };
    request.send();
    setTimeout(() => { document.body.textContent = "state " + request.readyState; }, 3000);
  </script></body></html>`);
  assert.match(html, /<body>state 1<\/body>/);
  assert.equal(network.pending.length, 1);
});

test("a synchronous request returns with its answer or throws", () => {
  const result = evaluateInDocument(
    `const sync = (address) => {
      const request = new XMLHttpRequest();
      request.open("GET", address, false);
      try { request.send(); } catch (error) { return [error.name, request.readyState]; }
      return [request.status, request.responseText, request.readyState];
    };
    return [sync("/items"), sync("/broken"), sync("/nothing")];`,
    { state: { resources: { "/items": { body: "now" }, "/broken": "failed" } } },
  );
  assert.deepEqual(result, [
    [200, "now", 4],
    ["NetworkError", 4],
    ["NetworkError", 4],
  ]);
});

test("calls out of order and invalid arguments throw what the standard names", () => {
  const result = evaluateInDocument(
    `const name = (action) => {
      const request = new XMLHttpRequest();
      try { return action(request) ?? "nothing"; } catch (error) { return error.name; }
    };
    const sent = (request) => { request.open("GET", "/x"); request.send(); };
    return [
      name((request) => request.send()),
      name((request) => request.setRequestHeader("a", "b")),
      name((request) => { sent(request); request.setRequestHeader("a", "b"); }),
      name((request) => { sent(request); request.withCredentials = true; }),
      name((request) => request.open("GET", "http://[")),
      name((request) => request.open("a b", "/x")),
      name((request) => request.open("trace", "/x")),
      name((request) => { request.open("GET", "/x"); request.setRequestHeader("a b", "c"); }),
      name((request) => { request.open("GET", "/x"); request.setRequestHeader("a", "b\\nc"); }),
      name((request) => { request.responseType = "json"; return request.responseText; }),
      name((request) => { request.responseType = "json"; request.open("GET", "/x", false); }),
      name((request) => { request.responseType = "unheard"; return "[" + request.responseType + "]"; }),
      name(() => new XMLHttpRequestUpload()),
    ];`,
  );
  assert.deepEqual(result, [
    ...Array(4).fill("InvalidStateError"),
    "SyntaxError",
    "SyntaxError",
    "SecurityError",
    "SyntaxError",
    "SyntaxError",
    "InvalidStateError",
    "InvalidAccessError",
    "[]",
    "TypeError",
  ]);
});

test("every response type is an object of the page", () => {
  const result = evaluateInDocument(
    `const read = (address, type, mime) => new Promise((resolve) => {
      const request = new XMLHttpRequest();
      request.open("GET", address);
      if (mime) request.overrideMimeType(mime);
      request.responseType = type;
      request.onload = () => resolve(request);
      request.send();
    });
    const json = await read("/json", "json");
    const buffer = await read("/json", "arraybuffer");
    const blob = await read("/json", "blob");
    const page = await read("/page", "document");
    const xml = await read("/xml", "");
    const latin = await read("/latin", "text", "text/plain;charset=iso-8859-2");
    return [
      json.response.a, json.response === json.response, buffer.response instanceof ArrayBuffer,
      buffer.response.byteLength, blob.response instanceof Blob, blob.response.type,
      page.response.querySelector("b").textContent, page.responseXML === page.response,
      xml.responseXML.documentElement.localName, (await read("/page", "")).responseXML,
      (await read("/page", "json")).response, (await read("/gone", "json")).response,
      latin.responseText,
    ];`,
    {
      state: {
        resources: {
          "/json": { body: { a: 1 } },
          "/page": { body: "<b>bold</b>", contentType: "text/html" },
          "/xml": { body: "<list><item/></list>", contentType: "application/xml" },
          "/gone": { status: 204 },
        },
      },
      files: { latin: new Uint8Array([0xb1]) },
    },
  );
  assert.deepEqual(result, [
    1,
    true,
    true,
    7,
    true,
    "application/json",
    "bold",
    true,
    "list",
    null,
    null,
    null,
    "ą",
  ]);
});

test("the interfaces have the names, constants and handlers of the standard", () => {
  const result = evaluateInDocument(`
    const request = new XMLHttpRequest();
    const order = [];
    request.addEventListener("loadstart", () => order.push("listener"));
    request.onloadstart = () => order.push("replaced");
    request.addEventListener("loadstart", () => order.push("second"));
    request.onloadstart = () => order.push("handler");
    request.open("GET", "/nothing");
    request.send();
    return [String(request), String(request.upload), XMLHttpRequest.name, XMLHttpRequest.DONE, request.LOADING,
      request instanceof XMLHttpRequestEventTarget, request.upload instanceof XMLHttpRequestUpload,
      request.onload, "ontimeout" in request, order];`);
  assert.deepEqual(result, [
    "[object XMLHttpRequest]",
    "[object XMLHttpRequestUpload]",
    "XMLHttpRequest",
    4,
    3,
    true,
    true,
    null,
    true,
    ["listener", "handler", "second"],
  ]);
});
