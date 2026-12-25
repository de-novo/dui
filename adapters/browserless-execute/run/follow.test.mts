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

for (const [kind, change] of [
  ["CSSOM", "document.styleSheets[0].insertRule('p { color: red; }')"],
  ["control", "document.querySelector('input').value = 'new'"],
]) {
  test(`a ${kind} write without a DOM mutation publishes a picture`, async (context) => {
    const server = await serve(context, {
      "/": [
        "text/html",
        `<!doctype html><style>p { display:block }</style><p>text</p><input><script>
        new EventSource('/events').onmessage = () => { ${change}; };
      </script>`,
      ],
    });
    const page = open(context, server.origin, true);
    assert.equal((await page.next()).follow, "opened");
    assert.equal((await page.next()).follow, "unchanged");
    server.send("save");
    const fact = await page.next();
    assert.equal(fact.follow, "changed");
    const result = page.result(fact.result);
    if (kind === "CSSOM") assert.match(JSON.stringify(result.stylesheets), /color: red/);
    else assert.match(JSON.stringify(result.tree), /"new"/);
  });
}
