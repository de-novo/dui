// Which headers of a page leave the file of a static build as the answer (Fetch §2.2.2).
import assert from "node:assert/strict";
import test from "node:test";
import { evaluateInDocument } from "../test-support/run-worker.mjs";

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
    return [await send("Accept", "application/json, text/plain, */*"), await fetched.text()];`,
    { files },
  );
  assert.deepEqual(texts, ["<svg/>", "<svg/>"]);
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
