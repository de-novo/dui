// What a page says of the errors that nobody handled, before and after the script is repaired.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open, serve } from "./test-support/served-page.mts";

// The second line of a script is line 5, column 3 of the file it was made of.
const map = { version: 3, sources: ["part.ts"], names: [], mappings: ";AAIE" };
const mapped = (script: string) =>
  `${script}\n//# sourceMappingURL=data:application/json;base64,${Buffer.from(JSON.stringify(map)).toString("base64")}`;

type Listed = { message: string; place?: object; boundary?: boolean };
type Result = {
  html: string;
  completedWithoutFatalError: boolean;
  errors: Listed[];
  loggedErrors: Listed[];
};

const FAULT = "new Error('nobody handles this')";
const FAULTS = {
  rejection: `Promise.reject(${FAULT})`,
  timer: `setTimeout(() => { throw ${FAULT}; }, 50)`,
  listener: `addEventListener('part', () => { throw ${FAULT}; }), dispatchEvent(new Event('part'))`,
};
const REPAIRED = "/src/part.ts?t=2";

const shows = (words: string) => `document.querySelector('p').textContent = '${words}';`;

/** A page that draws with `part`, which can be repaired. `versions` are other ones of it. */
async function openPage(
  context: TestContext,
  part: string,
  versions: Record<string, string> = { [REPAIRED]: shows("repaired") },
  options: string[] = [],
) {
  const project = realpathSync(mkdtempSync(path.join(tmpdir(), "dui-errors-")));
  context.after(() => rmSync(project, { recursive: true }));
  mkdirSync(path.join(project, "src"));
  writeFileSync(path.join(project, "src/part.ts"), "");
  const server = await serve(context, {
    "/": ["text/html", '<!doctype html><p>first</p><script type="module" src="/main.js"></script>'],
    "/main.js": [
      "text/javascript",
      "new EventSource('/events').onmessage = ({ data }) => import(data); import('/src/part.ts');",
    ],
    "/src/part.ts": ["text/javascript", mapped(part)],
    ...Object.fromEntries(
      Object.entries(versions).map(([file, text]) => [file, ["text/javascript", mapped(text)]]),
    ),
    "/other.js": ["text/javascript", "document.querySelector('p').title = 'other';"],
  });
  const page = open(context, server.origin, true, {}, ["--project-root", project, ...options]);
  const drawn: Result = page.result((await page.next()).result);
  assert.equal((await page.next()).follow, "unchanged", "the stream opened");
  /** What the page is after the server sent `script`, and that a fresh page is asked for then. */
  const after = async (script: string): Promise<Result> => {
    server.send(script);
    const result = page.result((await page.next()).result);
    const { follow, because } = await page.next();
    assert.deepEqual({ follow, because }, { follow: "reload", because: "errors" });
    return result;
  };
  return { drawn, after, server, page };
}

const text = (result: Result) => /<p[^>]*>(.*?)<\/p>/.exec(result.html)?.[1];
const place = { file: "src/part.ts", line: 5, column: 3 };

for (const [name, fault] of Object.entries(FAULTS)) {
  const part = `document.querySelector('p').textContent = 'drawn';\n${fault};`;

  test(`a page keeps what it drew after an error in a ${name}, until the script is repaired`, async (context) => {
    const { drawn, after } = await openPage(context, part);
    assert.equal(text(drawn), "drawn");
    assert.equal(drawn.completedWithoutFatalError, true);
    const [error, ...more] = drawn.errors;
    assert.deepEqual(more, []);
    assert.equal(error?.message, "nobody handles this");
    assert.deepEqual(error?.place, place);
    const repaired = await after(REPAIRED);
    assert.equal(text(repaired), "repaired");
    assert.deepEqual(repaired.errors, []);
  });
}

const HARMLESS = { raises: FAULTS.rejection, logs: "console.error(new Error('no answer'))" };
for (const [what, fault] of Object.entries(HARMLESS)) {
  test(`a whole page that ${what} an error at every opening is not opened again at each save`, async (context) => {
    const script = `${shows("drawn")}\n${fault};`;
    const { drawn, after, server, page } = await openPage(context, script, {
      "/other.js?t=2": shows("second"),
      "/other.js?t=3": shows("third"),
      [REPAIRED]: shows("repaired"),
    });
    const count = (result: Result) => result.errors.length + result.loggedErrors.length;
    assert.equal(count(drawn), 1);
    for (const save of ["/other.js", "/other.js?t=2", "/other.js?t=3"]) {
      server.send(save);
      const { result, follow } = await page.next();
      assert.equal(follow, "changed", save);
      assert.equal(count(page.result(result)), 1);
    }
    // The file that it comes from is another matter: that save opens the page once more.
    assert.equal(count(await after(REPAIRED)), 0);
  });
}

for (const [what, fault] of Object.entries(HARMLESS)) {
  test(`a page that ${what} an error is opened again for it once, and then only when a save shows nothing`, async (context) => {
    const folder = realpathSync(mkdtempSync(path.join(tmpdir(), "dui-opened-with-")));
    context.after(() => rmSync(folder, { recursive: true }));
    const versions = {
      // The line of the error moves with the edit.
      [REPAIRED]: `${shows("saved")}\n\n\n${fault};`,
      "/src/part.ts?t=3": "'the same picture';",
    };
    const openNext = () =>
      openPage(context, `${shows("drawn")}\n${fault};`, versions, [
        "--opened-with",
        path.join(folder, "errors"),
      ]);
    await (await openNext()).after(REPAIRED);

    const { after, server, page } = await openNext();
    for (const save of [REPAIRED, "/other.js"]) {
      server.send(save);
      assert.equal((await page.next()).follow, "changed", save);
    }
    await after("/src/part.ts?t=3");
  });
}

test("an error that left the page empty opens it again after any save", async (context) => {
  const nothing = "document.body.replaceChildren(document.createElement('main'));";
  const { drawn, after } = await openPage(context, `${nothing}\n${FAULTS.rejection};`, {
    "/other.js?t=2": "document.querySelector('main').title = 'other';",
  });
  assert.equal(drawn.errors.length, 1);
  assert.equal((await after("/other.js?t=2")).errors.length, 1);
});

test("an error that the page caught and logged is listed apart, until the script is repaired", async (context) => {
  // The second call has words only, and the same error twice is one.
  const caught = `const fault = new Error('no part');
    try { throw fault } catch (error) { console.error('%o', error); console.error('words'); console.error(error); }`;
  const { drawn, after } = await openPage(context, `\n${caught}`);
  assert.deepEqual(drawn.errors, []);
  const logged = drawn.loggedErrors.map((error) => ({
    message: error.message,
    place: error.place,
  }));
  assert.deepEqual(logged, [{ message: "no part", place }]);
  assert.deepEqual((await after(REPAIRED)).loggedErrors, []);
});

test("a page that logs words only goes on after an update", async (context) => {
  const words = "console.error('a warning'); console.error('%s', 'another')";
  const { drawn, server, page } = await openPage(context, `\n${words};`);
  assert.deepEqual([drawn.errors, drawn.loggedErrors], [[], []]);
  server.send(REPAIRED);
  assert.equal((await page.next()).follow, "changed");
  server.send("/other.js");
  assert.equal((await page.next()).follow, "changed", "it is still the same page");
});

test("a page that worked before stays open while it fails, and takes in the repair", async (context) => {
  const part = (version: number) => `/src/part.ts?t=${version}`;
  const { server, page } = await openPage(context, shows("whole"), {
    [part(2)]: `${shows("sorry")}\n${FAULTS.rejection};`,
    [part(3)]: `${shows("sorry")}\n${FAULTS.timer};`,
    [part(4)]: shows("whole"),
    [part(5)]: `\n${FAULTS.rejection};`,
    [part(6)]: "",
    [part(7)]: `${shows("sorry")}\n${FAULTS.rejection};`,
    [part(8)]: "",
    [part(9)]: shows("whole"),
  });
  const next = async (version: number) => {
    server.send(part(version));
    const result: Result = page.result((await page.next()).result);
    return [text(result), result.errors.length];
  };
  assert.deepEqual(await next(2), ["sorry", 1]);
  assert.deepEqual(await next(3), ["sorry", 1], "another error does not end it");
  assert.deepEqual(await next(4), ["whole", 0]);
  assert.deepEqual(await next(5), ["whole", 1], "an error is news without a change");
  assert.deepEqual(await next(6), ["whole", 0], "and so is its end");
  assert.deepEqual(await next(7), ["sorry", 1]);
  assert.deepEqual(await next(8), ["sorry", 0], "nothing draws the part again, as in a browser");
  assert.deepEqual(await next(9), ["whole", 0], "it is still the same page");
});

test("only an error held by a mounted error boundary fails the served picture", async (context) => {
  const script = `
    const fault = new Error('broken part');
    const other = new Error('broken part');
    console.error(other);
    console.error(fault);
    const instance = { state: { caught: fault } };
    const boundary = { type: { getDerivedStateFromError() {} }, stateNode: instance };
    const part = document.querySelector('p');
    part.__reactFiber$test = { return: boundary };
    part.textContent = 'fallback';
    window.clearFailure = () => { instance.state = {}; part.textContent = 'whole'; };
  `;
  const { drawn, server, page } = await openPage(context, script, {
    "/clear.js": "window.clearFailure();",
  });
  assert.deepEqual(
    drawn.loggedErrors.map((error) => error.boundary),
    [undefined, true],
  );
  assert.deepEqual(drawn.loggedErrors[1].place, place);
  server.send("/clear.js");
  const repaired: Result = page.result((await page.next()).result);
  assert.deepEqual(
    repaired.loggedErrors.map((error) => error.boundary),
    [undefined, undefined],
  );
});

test("a log alone, including a matching state on an ordinary component, is not a failure", async (context) => {
  const { drawn } = await openPage(
    context,
    `
    const fault = new Error('recoverable');
    const instance = { state: { caught: fault } };
    const part = document.querySelector('p');
    part.__reactFiber$test = { return: { stateNode: instance } };
    console.error(fault);
    part.textContent = 'updated';
  `,
  );
  assert.equal(drawn.loggedErrors.length, 1);
  assert.equal(drawn.loggedErrors[0].boundary, undefined);
});
