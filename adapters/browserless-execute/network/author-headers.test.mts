// Which headers of a page leave the file of a static build as the answer (Fetch §2.2.2).
import assert from "node:assert/strict";
import test from "node:test";
import { evaluateInDocument, runWorker } from "../test-support/run-worker.mjs";
import { open, serve } from "../test-support/served-page.mts";

const files = { "icons/flag.svg": "<svg/>" };

test("a file is the answer to a request that only names the types it reads", () => {
  const texts = evaluateInDocument(
    `const send = (name, value) => new Promise((resolve) => {
      const request = new XMLHttpRequest();
      request.open("GET", "icons/flag.svg");
      request.setRequestHeader(name, value);
      request.onload = () => resolve(request.responseText);
      request.send();
    });
    const fetched = await fetch("icons/flag.svg", { headers: { "Accept-Language": "ko" } });
    const accepted = await fetch("icons/flag.svg", { headers: { accept: "image/svg+xml" } });
    return [await send("Accept", "application/json, text/plain, */*"), await fetched.text(), await accepted.text()];`,
    { files },
  );
  assert.deepEqual(texts, ["<svg/>", "<svg/>", "<svg/>"]);
});

test("a request for a part of a file, or with a header of the page's own, waits", () => {
  const states = evaluateInDocument(
    `const send = (name, value) => {
      const request = new XMLHttpRequest();
      request.open("GET", "icons/flag.svg");
      request.setRequestHeader(name, value);
      request.send();
      return request;
    };
    const requests = [send("Range", "bytes=0-1"), send("X-Token", "a")];
    await new Promise((resolve) => setTimeout(resolve, 20));
    return requests.map((request) => request.readyState);`,
    { files },
  );
  assert.deepEqual(states, [1, 1]);
});

test("Accept never makes a cross-origin request eligible for a file or remote replay", () => {
  const url = "https://cdn.example/icons/flag.svg";
  const { network } = runWorker(
    `<!doctype html><script>
      fetch('${url}', { headers: { Accept: 'image/svg+xml' } });
      const xhr = new XMLHttpRequest();
      xhr.open('GET', '${url}');
      xhr.setRequestHeader('Accept', 'image/svg+xml');
      xhr.send();
    </script>`,
    {
      files,
      state: {
        environment: {
          remoteResources: {
            [url]: { status: "fetched", body: "remote", accessControlAllowOrigin: "*" },
          },
        },
      },
    },
  );
  assert.deepEqual(
    network.answered.filter((entry) => entry.url === url),
    [],
  );
  const pending = network.pending.filter((entry) => entry.url === url);
  assert.deepEqual(pending.map((entry) => entry.type).sort(), ["XMLHttpRequest", "fetch"]);
  for (const entry of pending) assert.match(entry.reason ?? "", /author headers/);
});

test("Accept cannot send script requests to a running server", async (context) => {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><script>
        fetch('/icons/flag.svg', { headers: { Accept: 'image/svg+xml' } });
        const xhr = new XMLHttpRequest();
        xhr.open('GET', '/icons/flag.svg');
        xhr.setRequestHeader('Accept', 'image/svg+xml');
        xhr.send();
      </script>`,
    ],
    "/icons/flag.svg": ["image/svg+xml", "<svg/>"],
  });
  const page = open(context, server.origin, false);
  await page.ended;
  assert.ok(!server.asked.includes("/icons/flag.svg"));
  const { pending } = page.result().network;
  assert.deepEqual(
    pending
      .filter((entry: { url: string }) => entry.url === server.origin + "/icons/flag.svg")
      .map((entry: { type: string }) => entry.type)
      .sort(),
    ["XMLHttpRequest", "fetch"],
  );
});
