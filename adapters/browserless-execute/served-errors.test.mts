// What a page says of the errors that nobody handled, before and after the script is repaired.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { open, serve } from "./test-support/served-page.mts";

// The second line of a script is line 5, column 3 of the file it was made of.
const map = { version: 3, sources: ["part.ts"], names: [], mappings: ";AAIE" };
const mapped = (script: string) =>
  `${script}\n//# sourceMappingURL=data:application/json;base64,${Buffer.from(JSON.stringify(map)).toString("base64")}`;

type Result = { html: string; errors: Listed[]; loggedErrors: Listed[] };
type Listed = { message: string; place?: object };

const FAULTS = {
  rejection: "Promise.reject(new Error('nobody handles this'))",
  timer: "setTimeout(() => { throw new Error('nobody handles this'); }, 50)",
  listener:
    "addEventListener('part', () => { throw new Error('nobody handles this'); }), dispatchEvent(new Event('part'))",
};

for (const [name, fault] of Object.entries(FAULTS)) {
  test(`a page keeps what it drew after an error in a ${name}, until the script is repaired`, async (context) => {
    const project = realpathSync(mkdtempSync(path.join(tmpdir(), "dui-errors-")));
    context.after(() => rmSync(project, { recursive: true }));
    mkdirSync(path.join(project, "src"));
    writeFileSync(path.join(project, "src/part.ts"), "");
    const part = (text: string, then: string) =>
      mapped(`document.querySelector('p').textContent = '${text}';\n${then};`);
    const server = await serve(context, {
      "/": [
        "text/html",
        '<!doctype html><p>first</p><script type="module" src="/main.js"></script>',
      ],
      "/main.js": [
        "text/javascript",
        "new EventSource('/events').onmessage = ({ data }) => import(data); import('/src/part.ts');",
      ],
      "/src/part.ts": ["text/javascript", part("drawn", fault)],
      "/src/part.ts?t=2": ["text/javascript", part("repaired", "")],
      "/other.js": ["text/javascript", "document.querySelector('p').title = 'other';"],
    });
    const page = open(context, server.origin, true, {}, ["--project-root", project]);
    const drawn = page.result((await page.next()).result);
    assert.equal((await page.next()).follow, "unchanged", "the stream opened");
    const text = (result: { html: string }) => /<p[^>]*>(.*?)<\/p>/.exec(result.html)?.[1];
    assert.equal(text(drawn), "drawn");
    assert.equal(drawn.completedWithoutFatalError, true);
    const [error, ...more] = drawn.errors;
    assert.deepEqual(more, []);
    assert.equal(error.message, "nobody handles this");
    assert.deepEqual(error.place, { file: "src/part.ts", line: 5, column: 3 });

    server.send("/other.js");
    const later = page.result((await page.next()).result);
    assert.equal(later.errors.length, 1, "another script repairs nothing");

    server.send("/src/part.ts?t=2");
    const repaired = page.result((await page.next()).result);
    assert.equal(text(repaired), "repaired");
    assert.deepEqual(repaired.errors, []);
  });
}

test("an error that the page caught and logged is listed apart, until the script is repaired", async (context) => {
  const project = realpathSync(mkdtempSync(path.join(tmpdir(), "dui-errors-")));
  context.after(() => rmSync(project, { recursive: true }));
  mkdirSync(path.join(project, "src"));
  writeFileSync(path.join(project, "src/part.ts"), "");
  // The second one holds words only, and the same error twice is one.
  const caught = `const fault = new Error('no part');\ntry { throw fault } catch (error) { console.error('%o', error); console.error('words'); console.error(error); }`;
  const server = await serve(context, {
    "/": ["text/html", '<!doctype html><p>first</p><script type="module" src="/main.js"></script>'],
    "/main.js": [
      "text/javascript",
      "new EventSource('/events').onmessage = ({ data }) => import(data); import('/src/part.ts');",
    ],
    "/src/part.ts": ["text/javascript", mapped(`\n${caught}`)],
    "/src/part.ts?t=2": [
      "text/javascript",
      mapped("document.querySelector('p').textContent = 'repaired';"),
    ],
  });
  const page = open(context, server.origin, true, {}, ["--project-root", project]);
  const drawn: Result = page.result((await page.next()).result);
  assert.equal((await page.next()).follow, "unchanged", "the stream opened");
  assert.deepEqual(drawn.errors, []);
  assert.deepEqual(
    drawn.loggedErrors.map(({ message, place }) => ({ message, place })),
    [{ message: "no part", place: { file: "src/part.ts", line: 5, column: 3 } }],
  );
  server.send("/src/part.ts?t=2");
  const repaired: Result = page.result((await page.next()).result);
  assert.deepEqual(repaired.loggedErrors, []);
});
