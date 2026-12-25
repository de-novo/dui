import assert from "node:assert/strict";
import { test } from "node:test";
import { open, serve } from "../test-support/served-page.mts";

test("a public asset of a served page cannot also answer a script request", async (context) => {
  const url = "https://cdn.example/image";
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><p>page</p><script>
      fetch('${url}');
      const xhr = new XMLHttpRequest();
      xhr.open('GET', '${url}');
      xhr.send();
    </script>`,
    ],
  });
  const page = open(context, server.origin, false, {
    environment: {
      remoteResources: {
        [url]: { status: "fetched", body: "asset", accessControlAllowOrigin: "*" },
      },
    },
  });
  await page.ended;
  const { pending } = page.result().network;
  assert.deepEqual(
    pending
      .filter((entry: { url: string }) => entry.url === url)
      .map((entry: { type: string }) => entry.type)
      .sort(),
    ["XMLHttpRequest", "fetch"],
  );
});
