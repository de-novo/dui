import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const worker = path.join(here, 'worker.mjs');

function runWorker(script) {
  const temp = mkdtempSync(path.join(tmpdir(), 'dui-accessor-runtime-'));
  const root = path.join(temp, 'root');
  mkdirSync(root, { recursive: true });
  const htmlPath = path.join(root, 'index.html');
  writeFileSync(htmlPath, `<!doctype html><html><head><meta charset="utf-8"></head><body><script type="module">${script}</script></body></html>`);
  const out = path.join(temp, 'result.json');
  const args = [
    '--experimental-vm-modules',
    '--battery-saver-mode',
    worker,
    '--html', htmlPath,
    '--base-url', 'https://generated.example/',
    '--root', root,
    '--out', out,
    '--width', '1024',
    '--height', '768',
    '--fixed-now', '1700000000000',
    '--seed', '7',
  ];
  try {
    const run = spawnSync(process.execPath, args, { encoding: 'utf8', timeout: 30_000 });
    assert.equal(run.status, 0, `worker failed\nstdout:\n${run.stdout}\nstderr:\n${run.stderr}`);
    return JSON.parse(readFileSync(out, 'utf8'));
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

test('an assignment to a standard accessor the runtime lacks is recorded', () => {
  const output = runWorker(`
    const span = document.createElement('span');
    document.body.appendChild(span);
    span.spellcheck = true;
  `);
  assert.equal(output.settled, true);
  assert.ok(output.missingBrowserApis.includes('HTMLElement.spellcheck'),
    `expected HTMLElement.spellcheck evidence: ${JSON.stringify(output.missingBrowserApis)}`);
});

test('assignments to implemented standard accessors are not recorded', () => {
  const output = runWorker(`
    const span = document.createElement('span');
    document.body.appendChild(span);
    span.innerText = 'implemented now';
    span.accessKey = 'k';
    span.title = 'reflected';
    span.offsetWidth;
    span.offsetWidth = 5;
    span.hidden = true;
    span.inert = true;
  `);
  for (const forbidden of ['HTMLElement.innerText', 'HTMLElement.accessKey', 'HTMLElement.title', 'HTMLElement.offsetWidth', 'HTMLElement.hidden', 'HTMLElement.inert']) {
    assert.ok(!output.missingBrowserApis.includes(forbidden),
      `${forbidden} must not be recorded: ${JSON.stringify(output.missingBrowserApis)}`);
  }
});

test('interface members are recorded with their declaring interface', () => {
  const output = runWorker(`
    const image = document.createElement('img');
    document.body.appendChild(image);
    image.fetchPriority = 'high';
  `);
  assert.ok(output.missingBrowserApis.includes('HTMLImageElement.fetchPriority'),
    `expected HTMLImageElement.fetchPriority: ${JSON.stringify(output.missingBrowserApis)}`);
});

test('reading a missing accessor stays undefined and unrecorded', () => {
  const output = runWorker(`
    const span = document.createElement('span');
    document.body.appendChild(span);
    const out = document.createElement('output');
    out.id = 'read-result';
    out.textContent = String(span.spellcheck) + ':' + ('spellcheck' in span);
    document.body.appendChild(out);
  `);
  assert.ok(!output.missingBrowserApis.includes('HTMLElement.spellcheck'),
    `a read must not record: ${JSON.stringify(output.missingBrowserApis)}`);
  // Reads keep the pre-probe undefined result. Presence answers true because a
  // recording setter is the only way to intercept writes at all, so the probe
  // contract is locked in deliberately.
  assert.match(output.html, /<output id="read-result">undefined:true<\/output>/);
});

test('a missing accessor write records once even across interfaces sharing it', () => {
  const output = runWorker(`
    const span = document.createElement('span');
    const div = document.createElement('div');
    document.body.append(span, div);
    span.spellcheck = true;
    div.spellcheck = false;
    span.spellcheck = true;
  `);
  const count = output.missingBrowserApis.filter((name) => name === 'HTMLElement.spellcheck').length;
  assert.equal(count, 1, JSON.stringify(output.missingBrowserApis));
});

test('runtime implementations establishing readonly state are undisturbed and unrecorded', () => {
  const output = runWorker(`
    const span = document.createElement('span');
    document.body.appendChild(span);
    const observer = new IntersectionObserver(() => {}, { root: span, threshold: 0.5 });
    observer.observe(span);
    const out = document.createElement('output');
    out.id = 'io-result';
    out.textContent = (observer.root === span) + ':' + observer.rootMargin + ':' + observer.thresholds.length;
    document.body.appendChild(out);
  `);
  assert.equal(output.settled, true);
  assert.match(output.html, /<output id="io-result">true:0px 0px 0px 0px:1<\/output>/);
  for (const forbidden of ['IntersectionObserver.root', 'IntersectionObserver.rootMargin', 'IntersectionObserver.thresholds']) {
    assert.ok(!output.missingBrowserApis.includes(forbidden),
      `${forbidden} is the runtime's own implementation state: ${JSON.stringify(output.missingBrowserApis)}`);
  }
});

test('a recorded write keeps the expando semantics it had before the probe', () => {
  const output = runWorker(`
    const span = document.createElement('span');
    document.body.appendChild(span);
    span.spellcheck = true;
    span.spellcheck = false;
    const out = document.createElement('output');
    out.id = 'write-result';
    out.textContent = String(span.spellcheck) + ':' + Object.prototype.hasOwnProperty.call(span, 'spellcheck');
    document.body.appendChild(out);
  `);
  assert.match(output.html, /<output id="write-result">false:true<\/output>/);
  const count = output.missingBrowserApis.filter((name) => name === 'HTMLElement.spellcheck').length;
  assert.equal(count, 1, JSON.stringify(output.missingBrowserApis));
});
