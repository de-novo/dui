// The page of a running local server: what the runtime asks that server for, and what it does
// with the changes the server sends. The server here is no tool, only the web's own standards.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import type { ChildProcess } from 'node:child_process';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import { fileURLToPath } from 'node:url';

type Fact = { follow?: string; result?: string; events?: number; reason?: string };
type Server = { origin: string; asked: string[]; send: (data: string) => void };

/** Answers `files` by path, and holds every request for `/events` open as an event stream. */
async function serve(context: TestContext, files: Record<string, [string, string]>): Promise<Server> {
  const asked: string[] = [];
  const streams = new Set<http.ServerResponse>();
  const server = http.createServer((request, response) => {
    const url = request.url ?? '/';
    asked.push(url);
    if (url === '/events') {
      response.writeHead(200, { 'content-type': 'text/event-stream' });
      response.write(': open\n\n');
      streams.add(response);
      return;
    }
    const file = files[url];
    response.writeHead(file ? 200 : 404, { 'content-type': file?.[0] ?? 'text/plain' });
    response.end(file?.[1] ?? 'missing');
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  context.after(() => { server.closeAllConnections(); server.close(); });
  const { port } = server.address() as AddressInfo;
  return {
    origin: `http://127.0.0.1:${port}`,
    asked,
    send: (data) => { for (const stream of streams) stream.write(`data: ${data}\n\n`); },
  };
}

/** Runs the worker on the page at `origin`; `next` gives the facts it reports, one by one. */
function open(context: TestContext, origin: string, follow: boolean) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'dui-served-test-')));
  writeFileSync(path.join(root, 'index.html'), '');
  writeFileSync(path.join(root, 'state.json'), '{}');
  const worker = fileURLToPath(new URL('worker.mjs', import.meta.url));
  const child: ChildProcess = spawn(process.execPath, [
    '--experimental-vm-modules', worker, '--html', path.join(root, 'index.html'), '--root', root,
    '--state-json', path.join(root, 'state.json'), '--out', path.join(root, 'out.json'),
    '--base-url', `${origin}/`, '--served', ...(follow ? ['--follow'] : []),
  ], { stdio: ['ignore', 'pipe', 'inherit'] });
  const ended = new Promise((resolve) => child.once('close', resolve));
  context.after(async () => {
    child.kill();
    await ended;
    rmSync(root, { recursive: true, force: true });
  });
  const lines = createInterface({ input: child.stdout! })[Symbol.asyncIterator]();
  return {
    ended,
    result: (file = path.join(root, 'out.json')) => JSON.parse(readFileSync(file, 'utf8')),
    async next(): Promise<Fact> {
      for (;;) {
        const line = await lines.next();
        assert.ok(!line.done, 'the worker ended');
        if (line.value.startsWith('{') && line.value.includes('"follow"')) return JSON.parse(line.value);
      }
    },
  };
}

test('a server is asked for parts of the page, never for the data the page fetches', async (context) => {
  const server = await serve(context, {
    '/': ['text/html', `<!doctype html><link rel="stylesheet" href="/page.css">
      <p></p><script type="module" src="/main.js"></script>`],
    '/main.js': ['text/javascript', `import { word } from '/word.js';
      const lazy = await import('/lazy.js');
      document.querySelector('p').textContent = word + lazy.word;
      fetch('/api/plain');
      const request = new XMLHttpRequest(); request.open('GET', '/api/xhr'); request.send();
      const data = document.createElement('link'); data.rel = 'preload'; data.as = 'fetch';
      data.href = '/api/preload'; document.head.append(data);`],
    '/word.js': ['text/javascript', 'export const word = "one";'],
    '/lazy.js': ['text/javascript', 'export const word = "two";'],
    '/page.css': ['text/css', 'p { color: red }'],
  });
  const page = open(context, server.origin, false);
  await page.ended;
  const result = page.result();
  assert.match(result.html, /<p>onetwo<\/p>/);
  assert.deepEqual([...server.asked].sort(), ['/', '/lazy.js', '/main.js', '/page.css', '/word.js']);
  const pending = result.network.pending.map((request: { url: string }) => new URL(request.url).pathname);
  assert.deepEqual(pending.sort(), ['/api/plain', '/api/preload', '/api/xhr']);
});

test('what the server sends reaches the open page, and each settled change is a new result', async (context) => {
  const server = await serve(context, {
    '/': ['text/html', '<!doctype html><p>first</p><script type="module" src="/main.js"></script>'],
    '/main.js': ['text/javascript', `new EventSource('/events').onmessage = ({ data }) => {
      if (data === 'reload') location.reload();
      else document.querySelector('p').textContent = data;
    };`],
  });
  const page = open(context, server.origin, true);
  const opened = await page.next();
  assert.equal(opened.follow, 'opened');
  assert.match(page.result(opened.result).html, /<p>first<\/p>/);
  let fact = await page.next();
  assert.equal(fact.follow, 'unchanged', 'the stream opened');
  server.send('second');
  fact = await page.next();
  assert.equal(fact.follow, 'changed');
  assert.match(page.result(fact.result).html, /<p>second<\/p>/);
  server.send('reload');
  assert.equal((await page.next()).follow, 'reload');
});

test('a message that the update client puts over the page is its reason, not a picture', async (context) => {
  const server = await serve(context, {
    '/': ['text/html', `<!doctype html><p>first</p><script type="module" src="/client.js"></script>
      <script type="module" src="/main.js"></script>`],
    '/client.js': ['text/javascript', `
      class Message extends HTMLElement {
        constructor(text) {
          super();
          const line = document.createElement('pre');
          line.textContent = text;
          this.attachShadow({ mode: 'open' }).append(line);
        }
      }
      customElements.define('some-message', Message);
      new EventSource('/events').onmessage = ({ data }) => {
        document.querySelector('some-message')?.remove();
        if (data.startsWith('error ')) document.body.append(new Message(data.slice(6)));
        else dispatchEvent(new CustomEvent('text', { detail: data }));
      };`],
    '/main.js': ['text/javascript', `addEventListener('text', ({ detail }) => {
      const note = document.createElement('aside');
      note.textContent = detail;
      document.body.append(note);
    });`],
  });
  const page = open(context, server.origin, true);
  assert.equal((await page.next()).follow, 'opened');
  assert.equal((await page.next()).follow, 'unchanged');
  server.send('error src/main.js:3:7 missing bracket');
  const broken = await page.next();
  assert.equal(broken.follow, 'broken');
  assert.equal(broken.result, undefined);
  assert.equal(broken.reason, 'src/main.js:3:7 missing bracket');
  server.send('repaired');
  const repaired = await page.next();
  assert.equal(repaired.follow, 'changed', 'what the application adds itself is part of the picture');
  assert.match(page.result(repaired.result).html, /<aside>repaired<\/aside>/);
});
