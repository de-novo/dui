// How the first connection of a page to its running server comes about, and how it fails.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lookup } from "node:dns/promises";
import http from "node:http";
import type { AddressInfo } from "node:net";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open } from "../test-support/served-page.mts";

/** A server at the address `host` with the page `script`; it takes WebSockets for `/live` only. */
async function serve(context: TestContext, host: string, script: string) {
  const server = http.createServer((_, response) =>
    response
      .writeHead(200, { "content-type": "text/html" })
      .end(`<!doctype html><p>first</p><script>${script}</script>`),
  );
  server.on("upgrade", ({ headers, url }, socket) => {
    if (url !== "/live") return void socket.end("HTTP/1.1 404 Not Found\r\n\r\n");
    const accept = createHash("sha1")
      .update(`${headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
      .digest("base64");
    const lines = ["Upgrade: websocket", "Connection: Upgrade", `Sec-WebSocket-Accept: ${accept}`];
    socket.write(`HTTP/1.1 101 Switching Protocols\r\n${lines.join("\r\n")}\r\n\r\n`);
    context.after(() => socket.destroy());
  });
  await new Promise<void>((resolve) => server.listen(0, host, resolve));
  context.after(() => {
    server.close();
    server.closeAllConnections();
  });
  return (server.address() as AddressInfo).port;
}

const show = "const show = (text) => { document.querySelector('p').textContent += ' ' + text; };";

test("a page that is busy at its start keeps its connection to localhost", async (context) => {
  const addresses = await lookup("localhost", { all: true });
  if (addresses.length < 2) return context.skip("localhost has one address here");
  const script = `${show}
    setTimeout(() => {
      const socket = new WebSocket('ws://' + location.host + '/live');
      socket.onopen = () => show('open');
      socket.onerror = () => show('error');
    });
    // The name is looked up during the first part, and the connection starts right before the next.
    const work = () => Atomics.wait(new Int32Array(new WebAssembly.Memory({initial:1, maximum:1, shared:true}).buffer), 0, 0, 300);
    for (let part = 0; part < 4; part += 1) setTimeout(work, part);`;
  const port = await serve(context, addresses[0].address, script);
  const at = ["--served-address", addresses[0].address];
  const pages = [1, 2, 3, 4].map(() => open(context, `http://localhost:${port}`, true, {}, at));
  const shown = pages.map(async (page) => {
    assert.equal((await page.next()).follow, "opened");
    return /<p>(.*?)<\/p>/.exec(page.result((await page.next()).result).html)?.[1];
  });
  assert.deepEqual(await Promise.all(shown), Array(4).fill("first open"));
});

test("a connection that the server refuses says error, then close", async (context) => {
  const script = `${show}
    const socket = new WebSocket('ws://' + location.host + '/other');
    socket.onerror = () => show('error');
    socket.onclose = ({ code, wasClean }) => show(['close', code, wasClean, socket.readyState].join(' '));`;
  const port = await serve(context, "127.0.0.1", script);
  const page = open(context, `http://127.0.0.1:${port}`, true);
  assert.equal((await page.next()).follow, "opened");
  const { result } = await page.next();
  assert.match(page.result(result).html, /<p>first error close 1006 false 3<\/p>/);
});
