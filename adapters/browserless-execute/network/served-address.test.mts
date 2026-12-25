// Two servers can share a port, one for each address of this computer. A page belongs to one.
import assert from "node:assert/strict";
import http from "node:http";
import type { AddressInfo } from "node:net";
import { networkInterfaces } from "node:os";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open } from "../test-support/served-page.mts";

const PAGE = `<!doctype html><p></p><script>
  const show = (text) => { document.querySelector('p').textContent += text + ' '; };
</script><script src="/part.js"></script><script>
  for (const host of [location.hostname, 'localhost', '127.0.0.1', '[::1]'])
    new EventSource('http://' + host + ':' + location.port + '/events')
      .onmessage = ({ data }) => show(host + '=' + data);
</script>`;

const hasIPv6 = Object.values(networkInterfaces()).some((all) =>
  all?.some(({ address }) => address === "::1"),
);

/** A server that says `name` in its script and its streams. */
async function serve(context: TestContext, name: string, host: string, port: number) {
  const hosts: string[] = [];
  const server = http.createServer(({ url, headers }, response) => {
    hosts.push(headers.host!);
    const kind = url === "/events" ? "event-stream" : url === "/part.js" ? "javascript" : "html";
    response.writeHead(200, { "content-type": `text/${kind}` });
    if (kind === "event-stream") return void response.write(`data: ${name}\n\n`);
    response.end(kind === "html" ? PAGE : `show('${name}')`);
  });
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, host, resolve);
  });
  context.after(() => {
    server.close();
    server.closeAllConnections();
  });
  return { port: (server.address() as AddressInfo).port, hosts };
}

for (const [name, address, other] of [
  ["localhost", "::1", "127.0.0.1"],
  ["localhost", "127.0.0.1", "[::1]"],
  ["[::1]", "::1", "127.0.0.1"],
  ["127.0.0.1", "127.0.0.1", "[::1]"],
]) {
  test(`a page of ${name} at ${address} hears nothing of ${other}`, async (context) => {
    if (!hasIPv6) return context.skip("this computer has one address");
    const own = await serve(context, "own", address, 0);
    const second = await serve(context, "other", other.replace(/[[\]]/g, ""), own.port);
    const options = ["--served-address", address];
    const page = open(context, `http://${name}:${own.port}`, true, {}, options);
    assert.equal((await page.next()).follow, "opened");
    let text = "";
    while (text.split("=own").length < 4) {
      const { result } = await page.next();
      if (result) text = /<p>(.*?)<\/p>/.exec(page.result(result).html)![1];
    }
    assert.ok(text.startsWith("own "), text);
    assert.ok(!text.includes("other"), text);
    assert.deepEqual(second.hosts, [], "the other server is not asked");
    assert.equal(own.hosts[0], `${name}:${own.port}`, "the page is asked for by its own name");
  });
}
