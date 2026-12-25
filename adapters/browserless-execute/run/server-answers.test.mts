// A page and its server that settle a change between them: one picture, of what they came to.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import http from "node:http";
import type { AddressInfo } from "node:net";
import type { Duplex } from "node:stream";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open } from "../test-support/served-page.mts";

/** The text of a short frame that a client sent; a client masks what it sends (RFC 6455 §5.3). */
function received(frame: Buffer) {
  const length = frame[1] & 127;
  const mask = frame.subarray(2, 6);
  return Buffer.from(
    frame.subarray(6, 6 + length).map((byte, at) => byte ^ mask[at % 4]),
  ).toString();
}

/**
 * Follows a page that shows each message of its server and answers it with `reply(text)`. The
 * server says `answer(text)` to that, after a moment.
 */
async function follow(
  context: TestContext,
  reply: string,
  answer: (text: string) => string | undefined,
) {
  let live: Duplex | undefined;
  const send = (text: string) =>
    live!.write(Buffer.concat([Buffer.from([0x81, text.length]), Buffer.from(text)]));
  const server = http.createServer((_, response) =>
    response.writeHead(200, { "content-type": "text/html" })
      .end(`<!doctype html><p>first</p><script>
      const reply = (text) => ${reply};
      const socket = new WebSocket('ws://' + location.host);
      socket.onmessage = ({ data }) => {
        document.querySelector('p').textContent = data;
        const said = reply(data);
        if (said) socket.send(said);
      };
    </script>`),
  );
  server.on("upgrade", ({ headers }, socket) => {
    const accept = createHash("sha1")
      .update(`${headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
      .digest("base64");
    const lines = ["Upgrade: websocket", "Connection: Upgrade", `Sec-WebSocket-Accept: ${accept}`];
    socket.write(`HTTP/1.1 101 Switching Protocols\r\n${lines.join("\r\n")}\r\n\r\n`);
    live = socket;
    socket.on("error", () => {});
    socket.on("data", (frame: Buffer) => {
      const text = (frame[0] & 15) === 1 ? answer(received(frame)) : undefined;
      if (text) setTimeout(() => socket.destroyed || send(text), 10);
    });
    context.after(() => socket.destroy());
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  context.after(() => {
    server.close();
    server.closeAllConnections();
  });
  const page = open(context, `http://127.0.0.1:${(server.address() as AddressInfo).port}`, true);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged", "the connection opened");
  return {
    send,
    /** What the next picture shows, and after how many messages. */
    async picture() {
      const { follow: word, events, result } = await page.next();
      assert.equal(word, "changed");
      return [/<p>(.*?)<\/p>/.exec(page.result(result).html)?.[1], events];
    },
  };
}

test("a save that the page and the server settle in steps gives one picture", async (context) => {
  const page = await follow(
    context,
    "text.startsWith('part') ? 'not alone ' + text : null",
    (text) => (text.endsWith("part") ? "part two" : "whole"),
  );
  // The second save would first show what is left of the first one.
  for (let save = 1; save <= 2; save++) {
    page.send("part");
    assert.deepEqual(await page.picture(), ["whole", 3]);
  }
});

test("what the page says without an answer keeps no picture back", async (context) => {
  const page = await follow(context, "'I show ' + text", () => undefined);
  page.send("one");
  assert.deepEqual(await page.picture(), ["one", 1]);
  page.send("two");
  assert.deepEqual(await page.picture(), ["two", 1]);
});

test("a page and a server that never stop answering get their picture", async (context) => {
  let number = 0;
  const page = await follow(context, "'and then?'", () => `step ${++number}`);
  page.send("step 0");
  assert.deepEqual(await page.picture(), ["step 8", 9]);
});

test("a sign of life that the page sends now and then is no part of a change", async (context) => {
  const page = await follow(
    context,
    "void setInterval(() => socket.send('ping'), 30000)",
    () => "pong",
  );
  page.send("one");
  assert.deepEqual(await page.picture(), ["one", 1]);
});
