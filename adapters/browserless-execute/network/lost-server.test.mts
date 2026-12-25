// What is said when the server of a followed page goes away, and when it is back.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import http from "node:http";
import type { AddressInfo } from "node:net";
import type { Duplex } from "node:stream";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open } from "../test-support/served-page.mts";

// The page itself would try again and reload at once; without a server neither helps.
const PAGE = `<!doctype html><p>first</p><script>
  const connect = () => {
    const stream = new EventSource('/events');
    stream.onmessage = ({ data }) => { if (data === 'close') stream.close(); document.querySelector('p').textContent = data; };
    stream.onerror = () => { setTimeout(connect, 1000); location.reload(); };
  };
  connect();
</script>`;

function start(port = 0, host = "127.0.0.1") {
  const streams = new Set<http.ServerResponse>();
  const asked: string[] = [];
  const server = http.createServer(({ url }, response) => {
    asked.push(url!);
    const stream = url === "/events";
    response.writeHead(200, { "content-type": stream ? "text/event-stream" : "text/html" });
    if (!stream) return void response.end(PAGE);
    response.write(": open\n\n");
    streams.add(response);
  });
  return new Promise<{
    port: number;
    asked: string[];
    send: (data: string) => void;
    stop: () => Promise<void>;
  }>((resolve, reject) =>
    server.once("error", reject).listen(port, host, () =>
      resolve({
        port: (server.address() as AddressInfo).port,
        asked,
        send: (data) => streams.forEach((stream) => stream.write(`data: ${data}\n\n`)),
        stop: () =>
          new Promise((closed) => {
            server.close(() => closed());
            server.closeAllConnections();
          }),
      }),
    ),
  );
}

async function followed(context: TestContext) {
  const server = await start();
  const page = open(context, `http://127.0.0.1:${server.port}`, true);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged", "the stream opened");
  return { server, page };
}

test("a lost server is said once, and the page is asked for again only when it is back", async (context) => {
  const { server, page } = await followed(context);
  const asked = server.asked.length;
  await server.stop();
  assert.equal((await page.next()).follow, "lost");
  const later = page.next();
  const early = await Promise.race([
    later,
    new Promise((resolve) => setTimeout(resolve, 1500, null)),
  ]);
  assert.equal(early, null, "nothing is said while the server is away");
  const again = await start(server.port);
  context.after(() => again.stop());
  assert.equal((await later).follow, "reload");
  assert.deepEqual(
    [server.asked.length, again.asked],
    [asked, []],
    "nothing was asked to find out",
  );
});

test("a server that was localhost is back at either address of this computer", async (context) => {
  for (const name of ["localhost", "127.0.0.1"]) {
    const server = await start();
    const at = ["--served-address", "127.0.0.1"];
    const page = open(context, `http://${name}:${server.port}`, true, {}, at);
    assert.equal((await page.next()).follow, "opened");
    assert.equal((await page.next()).follow, "unchanged", "the stream opened");
    await server.stop();
    assert.equal((await page.next()).follow, "lost");
    const later = page.next();
    const again = await start(server.port, "::1").catch(() => null);
    if (!again) return context.skip("this computer has one address");
    context.after(() => again.stop());
    const pause = new Promise((resolve) => setTimeout(resolve, 2500, null));
    const word = (await Promise.race([later, pause])) as { follow: string } | null;
    assert.equal(word?.follow, name === "localhost" ? "reload" : undefined, name);
  }
});

test("a connection that the page closes itself is not lost", async (context) => {
  const { server, page } = await followed(context);
  context.after(() => server.stop());
  server.send("close");
  assert.equal((await page.next()).follow, "changed");
  await assert.rejects(page.next(), /the worker ended/, "nothing can change any more");
});

test("a page that closes a socket which has failed already lost it", async (context) => {
  const page = `<!doctype html><script>
    const socket = new WebSocket(location.origin.replace('http', 'ws'));
    socket.onerror = socket.onclose = () => { socket.close(); setTimeout(() => location.reload(), 100); };
  </script>`;
  const server = http.createServer((_, response) =>
    response.writeHead(200, { "content-type": "text/html" }).end(page),
  );
  const sockets: Duplex[] = [];
  server.on("upgrade", ({ headers }, socket) => {
    const accept = createHash("sha1")
      .update(`${headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
      .digest("base64");
    const lines = ["Upgrade: websocket", "Connection: Upgrade", `Sec-WebSocket-Accept: ${accept}`];
    socket.write(`HTTP/1.1 101 Switching Protocols\r\n${lines.join("\r\n")}\r\n\r\n`);
    sockets.push(socket);
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  context.after(() => {
    server.close();
    server.closeAllConnections();
  });
  const { port } = server.address() as AddressInfo;
  const followed = open(context, `http://127.0.0.1:${port}`, true);
  assert.equal((await followed.next()).follow, "opened");
  assert.equal((await followed.next()).follow, "unchanged", "the socket opened");
  for (const socket of sockets) socket.destroy();
  assert.equal((await followed.next()).follow, "lost");
  assert.equal((await followed.next()).follow, "reload");
});
