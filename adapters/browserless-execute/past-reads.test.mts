// How many questions about its layout a followed page is reported to have asked, save after save.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open, serve } from "./test-support/served-page.mts";

type Reads = {
  count: number;
  lookupCount: number;
  reads: { api: string; xpath: string }[];
  lookups: object[];
};

const PATH = "/html[1]/body[1]/main[1]";
const BOX = { x: 0, y: 0, width: 100, height: 20 };

/** A page that runs `draw(main, number)` when it opens and at each message, and its reads then. */
async function follow(context: TestContext, draw: string) {
  const server = await serve(context, {
    "/": [
      "text/html",
      '<!doctype html><main></main><script type="module" src="/main.js"></script>',
    ],
    "/main.js": [
      "text/javascript",
      `const main = document.querySelector('main');
       const draw = (main, number) => { ${draw} };
       draw(main, 0);
       new EventSource('/events').onmessage = ({ data }) => draw(main, Number(data));`,
    ],
  });
  const boxes = Object.fromEntries(["", "/p[1]", "/p[2]"].map((end) => [PATH + end, BOX]));
  const folder = mkdtempSync(path.join(tmpdir(), "dui-past-reads-"));
  context.after(() => rmSync(folder, { recursive: true, force: true }));
  const measurements = path.join(folder, "measurements.json");
  writeFileSync(measurements, JSON.stringify({ round: 1, boxes, lookups: [] }));
  const page = open(context, server.origin, true, {}, ["--measurements", measurements]);
  const opened = await page.next();
  assert.equal(opened.follow, "opened");
  assert.equal((await page.next()).follow, "unchanged", "the stream opened");
  return {
    opened: page.result(opened.result!).measurementReads as Reads,
    /** The questions of the picture after save `number`. */
    async save(number: number): Promise<Reads> {
      server.send(String(number));
      const fact = await page.next();
      assert.equal(fact.follow, "changed");
      return page.result(fact.result!).measurementReads;
    },
  };
}

async function sizes(page: { save: (number: number) => Promise<Reads> }) {
  const all = [];
  for (let number = 1; number <= 5; number++) {
    const { count, reads, lookupCount, lookups } = await page.save(number);
    assert.equal(count, reads.length);
    assert.equal(lookupCount, lookups.length);
    all.push([count, lookupCount]);
  }
  return all;
}

test("elements that a save makes again ask as much after each save", async (context) => {
  const page = await follow(
    context,
    `main.innerHTML = '<p></p><p></p>';
     main.title = number + ' ' + [...main.children].map((one) => one.offsetWidth).join();`,
  );
  assert.equal(page.opened.count, 2);
  assert.deepEqual(await sizes(page), Array(5).fill([4, 4]));
});

test("an element that stays and is asked the same again counts once", async (context) => {
  const page = await follow(
    context,
    `main.title = number + ' ' + main.offsetWidth + ' ' + main.getBoundingClientRect().height;`,
  );
  assert.equal(page.opened.count, 2);
  const all = await sizes(page);
  assert.deepEqual(all, Array(5).fill(all[0]));
});

test("what a save asks for the first time stays in the list as long as its element", async (context) => {
  const page = await follow(
    context,
    `if (number === 1) main.innerHTML = '<p></p>';
     if (number === 3) main.innerHTML = '';
     main.title = number + ' ' + (number === 1 ? main.firstChild.offsetHeight : 0);`,
  );
  const asked = async (number: number) =>
    (await page.save(number)).reads.map(({ api, xpath }) => `${api} ${xpath}`);
  const question = `offsetHeight ${PATH}/p[1]`;
  assert.deepEqual(await asked(1), [question]);
  assert.deepEqual(await asked(2), [question]);
  assert.deepEqual(await asked(3), []);
  assert.deepEqual(await asked(4), []);
});
