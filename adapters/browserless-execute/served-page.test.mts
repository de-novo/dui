// The page of a running local server: what the runtime asks that server for, and what it does
// with the changes the server sends. The server here is no tool, only the web's own standards.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import type { ServedInput } from "./network/served-inputs.mts";
import { open, serve } from "./test-support/served-page.mts";

test("a server is asked for parts of the page, never for the data the page fetches", async (context) => {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><link rel="stylesheet" href="/page.css">
      <p></p><script type="module" src="/main.js"></script>`,
    ],
    "/main.js": [
      "text/javascript",
      `import { word } from '/word.js';
      const lazy = await import('/lazy.js');
      document.querySelector('p').textContent = word + lazy.word;
      fetch('/api/plain');
      const request = new XMLHttpRequest(); request.open('GET', '/api/xhr'); request.send();
      const data = document.createElement('link'); data.rel = 'preload'; data.as = 'fetch';
      data.href = '/api/preload'; document.head.append(data);`,
    ],
    "/word.js": ["text/javascript", 'export const word = "one";'],
    "/lazy.js": ["text/javascript", 'export const word = "two";'],
    "/page.css": ["text/css", "p { color: red }"],
  });
  const page = open(context, server.origin, false);
  await page.ended;
  const result = page.result();
  assert.match(result.html, /<p>onetwo<\/p>/);
  assert.deepEqual([...server.asked].sort(), [
    "/",
    "/lazy.js",
    "/main.js",
    "/page.css",
    "/word.js",
  ]);
  const pending = result.network.pending.map(
    (request: { url: string }) => new URL(request.url).pathname,
  );
  assert.deepEqual(pending.sort(), ["/api/plain", "/api/preload", "/api/xhr"]);
});

test("a page of words alone needs no script", async (context) => {
  const server = await serve(context, {
    "/": ["text/html", "<!doctype html><title>Words</title><p>words only</p>"],
  });
  const page = open(context, server.origin, false);
  await page.ended;
  const result = page.result();
  assert.equal(result.completedWithoutFatalError, true);
  assert.match(result.html, /<p>words only<\/p>/);
});

test("an answer that is no image fires the error of the image", async (context) => {
  const pixel = '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>';
  const image = (name: string) =>
    `<img src="${name}" onload="this.alt='shown'" onerror="this.alt='broken'">`;
  const server = await serve(context, {
    "/": ["text/html", `<!doctype html>${image("/page.png")}${image("/a.svg")}`],
    // A server of a single-page app answers any address with its page.
    "/page.png": ["text/html", "<!doctype html><p>the app</p>"],
    "/a.svg": ["image/svg+xml", pixel],
  });
  const page = open(context, server.origin, false);
  await page.ended;
  const { html, served } = page.result();
  assert.deepEqual(
    [...html.matchAll(/alt="(\w+)"/g)].map((match) => match[1]),
    ["broken", "shown"],
  );
  // The page of the app changes with each save, the missing image does not.
  const images = served.inputs.filter((input: ServedInput) => input.destination === "image");
  assert.deepEqual(
    images.map((image: ServedInput) => [new URL(image.url).pathname, image.sha256 !== null]),
    [
      ["/page.png", false],
      ["/a.svg", true],
    ],
  );
});

test("a result names what the page loaded, with a digest, and what the server refused", async (context) => {
  const files: Record<string, [string, string]> = {
    "/": [
      "text/html",
      `<!doctype html><link rel="stylesheet" href="/page.css"><link rel="stylesheet" href="/gone.css">
      <script type="module" src="/main.js"></script>`,
    ],
    "/main.js": ["text/javascript", "document.body.append('ready');"],
    "/page.css": ["text/css", "p { color: red }"],
  };
  const server = await serve(context, files);
  const page = open(context, server.origin, false);
  await page.ended;
  const { served } = page.result();
  const digest = (file: string) => createHash("sha256").update(files[file][1]).digest("hex");
  assert.deepEqual(
    served.inputs.toSorted((a: { url: string }, b: { url: string }) => a.url.localeCompare(b.url)),
    [
      { url: `${server.origin}/`, destination: "document", sha256: digest("/") },
      { url: `${server.origin}/gone.css`, destination: "style", sha256: null },
      { url: `${server.origin}/main.js`, destination: "script", sha256: digest("/main.js") },
      { url: `${server.origin}/page.css`, destination: "style", sha256: digest("/page.css") },
    ],
  );
  assert.equal(served.message, null);
});

test("what the server sends reaches the open page, and each settled change is a new result", async (context) => {
  const server = await serve(context, {
    "/": ["text/html", '<!doctype html><p>first</p><script type="module" src="/main.js"></script>'],
    "/main.js": [
      "text/javascript",
      `new EventSource('/events').onmessage = ({ data }) => {
      if (data === 'reload') location.reload();
      else document.querySelector('p').textContent = data;
    };`,
    ],
  });
  const page = open(context, server.origin, true);
  const opened = await page.next();
  assert.equal(opened.follow, "opened");
  assert.match(page.result(opened.result).html, /<p>first<\/p>/);
  let fact = await page.next();
  assert.equal(fact.follow, "unchanged", "the stream opened");
  server.send("second");
  fact = await page.next();
  assert.equal(fact.follow, "changed");
  assert.match(page.result(fact.result).html, /<p>second<\/p>/);
  server.send("reload");
  assert.equal((await page.next()).follow, "reload");
});

test("a message that the update client puts over the page is its reason, not a picture", async (context) => {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><p>first</p><script type="module" src="/client.js"></script>
      <script type="module" src="/main.js"></script>`,
    ],
    "/client.js": [
      "text/javascript",
      `
      class Message extends HTMLElement {
        constructor(text) {
          super();
          const line = document.createElement('pre');
          line.textContent = text;
          line.style.cssText = 'position: fixed; inset: 0';
          this.attachShadow({ mode: 'open' }).append(line);
        }
      }
      customElements.define('some-message', Message);
      new EventSource('/events').onmessage = ({ data }) => {
        document.querySelector('some-message')?.remove();
        if (data.startsWith('error ')) document.body.append(new Message(data.slice(6)));
        else dispatchEvent(new CustomEvent('text', { detail: data }));
      };`,
    ],
    "/main.js": [
      "text/javascript",
      `addEventListener('text', ({ detail }) => {
      const note = document.createElement('aside');
      note.textContent = detail;
      document.body.append(note);
    });`,
    ],
  });
  const page = open(context, server.origin, true);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged");
  server.send("error src/main.js:3:7 missing bracket");
  const broken = await page.next();
  assert.equal(broken.follow, "broken");
  assert.equal(broken.result, undefined);
  assert.equal(broken.reason, "src/main.js:3:7 missing bracket");
  server.send("repaired");
  const repaired = await page.next();
  assert.equal(
    repaired.follow,
    "changed",
    "what the application adds itself is part of the picture",
  );
  assert.match(page.result(repaired.result).html, /<aside>repaired<\/aside>/);
});

test("in a bundle of named modules the update client is told from the application", async (context) => {
  const overlay = `window.overlay = (text) => {
      const frame = document.createElement('iframe');
      frame.style.cssText = 'position: fixed; top: 0; left: 0; width: 100%; height: 100%';
      frame.onload = () => { frame.contentDocument.body.innerHTML = '<div>' + text + '</div>'; };
      document.body.append(frame);
    };
    //# sourceURL=bundle:///tool/client/overlay.js`;
  const client = `new EventSource('/events').onmessage = ({ data }) => {
      if (data.startsWith('error ')) overlay(data.slice(6)); else dispatchEvent(new CustomEvent('text'));
    };
    //# sourceURL=bundle:///tool/client/index.js`;
  const app = `addEventListener('text', () => {
      const dialog = document.createElement('dialog');
      dialog.textContent = 'own dialog';
      document.body.append(dialog);
    });
    //# sourceURL=bundle:///src/app.js`;
  const server = await serve(context, {
    "/": ["text/html", '<!doctype html><p>first</p><script src="/bundle.js"></script>'],
    "/bundle.js": [
      "text/javascript",
      [overlay, client, app].map((text) => `(0, eval)(${JSON.stringify(text)});`).join("\n"),
    ],
  });
  const page = open(context, server.origin, true);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged");
  server.send("text");
  assert.equal((await page.next()).follow, "changed");
  server.send("error app.js:2 missing bracket");
  const broken = await page.next();
  assert.equal(broken.follow, "broken");
  assert.equal(broken.reason, "app.js:2 missing bracket");
});

test("a script that the update client calls speaks for it, but only when it covers the page", async (context) => {
  const server = await serve(context, {
    "/": [
      "text/html",
      `<!doctype html><p>first</p><script src="/messages.js"></script><script src="/client.js"></script>`,
    ],
    "/messages.js": [
      "text/javascript",
      `window.show = (text, place) => {
        const holder = document.createElement('script');
        const message = document.createElement('div');
        message.style.cssText = 'position: fixed;' + place;
        message.textContent = text;
        holder.type = 'text/plain'; holder.style.display = 'block';
        holder.append(message); document.body.append(holder);
      };`,
    ],
    "/client.js": [
      "text/javascript",
      `show('ready', 'bottom: 20px; left: 20px');
      new EventSource('/events').onmessage = ({ data }) => {
        if (data === 'badge') show('building', 'bottom: 20px; left: 20px'); else show(data, 'inset: 0');
      };`,
    ],
  });
  const page = open(context, server.origin, true);
  assert.equal((await page.next()).follow, "opened");
  assert.equal((await page.next()).follow, "unchanged");
  server.send("badge");
  assert.equal((await page.next()).follow, "changed");
  server.send("main.js:1 missing bracket");
  assert.equal((await page.next()).reason, "main.js:1 missing bracket");
});
