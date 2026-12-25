import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

describe("served resource waits", { concurrency: true }, () => {
  test(
    "closing the caller pipe interrupts a synchronous resource wait",
    { timeout: 12000 },
    async (context) => {
      let started!: () => void;
      const waiting = new Promise<void>((resolve) => {
        started = resolve;
      });
      const server = await serve(
        context,
        {
          "/": [
            "text/html",
            `<!doctype html><p>page</p><script>
      new EventSource('/events').onmessage = () => import('/waiting.js');
    </script>`,
          ],
        },
        (request) => {
          if (request.url !== "/waiting.js") return false;
          started();
          return true;
        },
      );
      const page = open(context, server.origin, true);
      assert.equal((await page.next()).follow, "opened");
      await page.next();
      server.send("change");
      await waiting;
      page.hangUp();
      await page.ended;
    },
  );

  test(
    "a stalled resource fails with its reason while a slow one keeps making progress",
    { timeout: 50000 },
    async (context) => {
      const server = await serve(
        context,
        {
          "/": [
            "text/html",
            `<!doctype html><p>page</p><script type="module" src="/main.js"></script>`,
          ],
          "/main.js": [
            "text/javascript",
            `
       import '/slow.js';
       import '/stalled.js';
    `,
          ],
        },
        (request, response) => {
          if (!["/stalled.js", "/slow.js"].includes(request.url ?? "")) return false;
          response.writeHead(200, { "content-type": "text/javascript" });
          response.write("// start");
          if (request.url === "/slow.js") {
            const progress = setInterval(() => response.write("."), 5000);
            const end = setTimeout(() => response.end(), 32000);
            response.on("close", () => {
              clearInterval(progress);
              clearTimeout(end);
            });
          }
          return true;
        },
      );
      const page = open(context, server.origin, false);
      await page.ended;
      const result = page.result();
      assert.ok(
        result.served.inputs.some(
          (entry: { url: string; sha256: string | null }) =>
            entry.url.endsWith("/slow.js") && entry.sha256,
        ),
      );
      const failure = result.network.failed.find((entry: { url: string }) =>
        entry.url.endsWith("/stalled.js"),
      );
      assert.match(failure?.reason ?? "", /30 seconds/);
    },
  );

  test(
    "an unanswered update fails without closing an idle stream",
    { timeout: 50000 },
    async (context) => {
      const server = await serve(
        context,
        {
          "/": [
            "text/html",
            `<!doctype html><p>page</p><script>
      const stream = new EventSource('/events');
      stream.onmessage = async ({data}) => {
        if (data === 'start') {
          try { await fetch('/?stall'); } catch { document.querySelector('p').textContent = 'failed'; }
        } else document.querySelector('p').textContent = data;
      };
    </script>`,
          ],
        },
        (request) => request.url === "/?stall",
      );
      const page = open(context, server.origin, true);
      assert.equal((await page.next()).follow, "opened");
      assert.equal((await page.next()).follow, "unchanged");
      server.send("start");
      const report = await page.next();
      assert.equal(report.follow, "changed");
      const result = page.result(report.result);
      assert.match(result.html, /<p>failed<\/p>/);
      const failure = result.network.failed.find((entry: { url: string }) =>
        entry.url.endsWith("/?stall"),
      );
      assert.match(failure?.reason ?? "", /30 seconds/);
      server.send("still here");
      const next = await page.next();
      assert.equal(next.follow, "changed");
      assert.match(page.result(next.result).html, /<p>still here<\/p>/);
    },
  );
});
