// Scripts and modules of a served page, by the rules of the HTML Standard.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { TestContext } from "node:test";
import { open, serve } from "./test-support/served-page.mts";

type Files = Record<string, [string, string]>;
const script = (text: string): [string, string] => ["text/javascript", text];

/** What the page wrote with `say`, in order. */
async function said(context: TestContext, body: string, files: Files) {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><body><script>
      const say = (word) => document.body.append(Object.assign(document.createElement('i'), { textContent: word }));
    </script>${body}`,
    ],
    ...files,
  });
  const page = open(context, server.origin, false);
  await page.ended;
  const result = page.result();
  const words = [...result.html.matchAll(/<i>(.*?)<\/i>/g)].map(([, word]) => word);
  return { words, asked: server.asked, errors: result.errors as { message: string }[] };
}

test("an import map names the modules of a page", async (context) => {
  const { words, asked } = await said(
    context,
    `
    <script type="importmap">{"imports": {"word": "/lib/word.js", "lib/": "/lib/"}}</script>
    <script type="module">
      import { word } from 'word';
      say(word); say((await import('lib/late.js')).default); say(import.meta.resolve('word'));
    </script>`,
    {
      "/lib/word.js": script('export const word = "mapped";'),
      "/lib/late.js": script('import { word } from "word"; export default word + " late";'),
    },
  );
  assert.deepEqual(words.slice(0, 2), ["mapped", "mapped late"]);
  assert.match(words[2], /^http:.*\/lib\/word\.js$/);
  assert.equal(asked.filter((url) => url === "/lib/word.js").length, 1);
});

test("JSON and CSS are modules when the import says so", async (context) => {
  const { words } = await said(
    context,
    `<p>x</p><script type="module">
      import data from '/data.json' with { type: 'json' };
      import sheet from '/page.css' with { type: 'css' };
      say(data.list.length); say(data instanceof Object); say(sheet instanceof CSSStyleSheet);
      document.adoptedStyleSheets = [sheet];
      say(getComputedStyle(document.querySelector('p')).color);
      const late = await import('/data.json', { with: { type: 'json' } });
      say(late.default === data);
    </script>`,
    {
      "/data.json": ["application/json", '{"list":[1,2]}'],
      "/page.css": ["text/css", "p { color: rgb(1, 2, 3) }"],
    },
  );
  assert.deepEqual(words, ["2", "true", "true", "rgb(1, 2, 3)", "true"]);
});

test("an answer of another type is no module", async (context) => {
  const { words } = await said(
    context,
    `<script type="module">
      for (const load of [() => import('/page'), () => import('/data.json')]) {
        try { await load(); say('loaded'); } catch { say('refused'); }
      }
    </script>`,
    { "/page": ["text/html", "<!doctype html>"], "/data.json": ["application/json", "1"] },
  );
  assert.deepEqual(words, ["refused", "refused"]);
});

test("an inserted script runs as a task of its own, then says that it was loaded", async (context) => {
  const { words } = await said(
    context,
    `<script>
      const add = (src, type = '') => {
        const script = document.createElement('script');
        script.type = type; script.src = src;
        script.onload = () => say('load ' + src); script.onerror = () => say('error ' + src);
        document.head.append(script);
      };
      add('/classic.js'); add('/module.js', 'module'); add('/missing.js'); add('/broken.js', 'module');
      say('added');
      Promise.resolve().then(() => say('microtask'));
    </script>`,
    {
      "/classic.js": script('say("classic " + document.currentScript.getAttribute("src"));'),
      "/module.js": script('import "/part.js"; say("module " + document.currentScript);'),
      "/part.js": script('say("part");'),
      "/broken.js": script('import "/nowhere.js"; say("never");'),
    },
  );
  assert.deepEqual(words, [
    "added",
    "microtask",
    "classic /classic.js",
    "load /classic.js",
    "part",
    "module null",
    "load /module.js",
    "error /missing.js",
    "error /broken.js",
  ]);
});

test("a script stays the current one until its microtasks have run", async (context) => {
  const { words } = await said(
    context,
    `<script id="one">
      const name = () => document.currentScript?.id ?? 'none';
      say(name());
      Promise.resolve().then(() => say(name())).then(() => say(name()));
      setTimeout(() => say(name()));
    </script><script id="two">say(name());</script>`,
    {},
  );
  assert.deepEqual(words, ["one", "one", "one", "two", "none"]);
});
