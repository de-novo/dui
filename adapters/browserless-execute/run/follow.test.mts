// A followed page ends with the process that reads what it says.
import assert from "node:assert/strict";
import { test } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

test("the page ends when its caller is gone", async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script>new EventSource('/events')</script>"],
  });
  const page = open(context, server.origin, true);
  await page.next();
  page.hangUp();
  await page.ended;
});

test("the page says that it heard the server before it takes the change in", async (context) => {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><p>1</p><script>
        new EventSource("/events").onmessage = ({ data }) => {
          document.querySelector("p").textContent = data;
        };
      </script>`,
    ],
  });
  const page = open(context, server.origin, true);
  assert.equal((await page.word()).follow, "opened");
  while ((await page.word()).follow !== "unchanged");
  server.send("2");
  assert.deepEqual(await page.word(), { follow: "heard" });
  assert.equal((await page.word()).follow, "changed");
});

test("the page says when it listens, after what it loaded and before what it hears", async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><script>new EventSource('/events')</script>"],
  });
  const page = open(context, server.origin, true);
  const words = [await page.word(), await page.word(), await page.word(), await page.word()];
  assert.deepEqual(
    words.map((fact) => fact.follow),
    ["opened", "heard", "listens", "unchanged"],
  );
  server.send("2");
  assert.equal((await page.word()).follow, "heard");
  assert.equal((await page.word()).follow, "unchanged", "it listens already");
});
