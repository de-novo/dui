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
  const temp = mkdtempSync(path.join(tmpdir(), 'dui-innertext-runtime-'));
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

// Serialize the exact child-node structure so assertions do not depend on
// HTML serialization, which concatenates adjacent text nodes.
const structureHarness = `
  function structure(host) {
    return [...host.childNodes].map((node) =>
      node.nodeType === 3 ? 'text:' + node.data : node.localName).join('|');
  }
  function report(id, value) {
    const out = document.createElement('output');
    out.id = id;
    out.textContent = value;
    document.body.appendChild(out);
  }
`;

test('innerText setter replaces all children with one text node for plain text', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    const bold = document.createElement('b');
    bold.textContent = 'old';
    host.appendChild(bold);
    host.appendChild(document.createTextNode('tail'));
    document.body.appendChild(host);
    host.innerText = 'replacement';
    report('result', structure(host));
  `);
  assert.equal(output.settled, true);
  assert.match(output.html, /<output id="result">text:replacement<\/output>/);
});

test('innerText setter turns each LF, CR and CRLF into one br in order', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    document.body.appendChild(host);
    host.innerText = 'alpha\\nbeta\\r\\ngamma\\rdelta';
    report('result', structure(host));
  `);
  assert.match(output.html, /<output id="result">text:alpha\|br\|text:beta\|br\|text:gamma\|br\|text:delta<\/output>/);
});

test('innerText setter drops empty runs and breaks consecutive newlines into adjacent brs', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    document.body.appendChild(host);
    host.innerText = '\\n\\n';
    report('result', structure(host) || 'empty');
    host.innerText = '';
    report('cleared', structure(host) || 'empty');
  `);
  assert.match(output.html, /<output id="result">br\|br<\/output>/);
  assert.match(output.html, /<output id="cleared">empty<\/output>/);
});

test('innerText setter converts null to the empty string like a browser', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    host.textContent = 'old';
    document.body.appendChild(host);
    host.innerText = null;
    report('result', structure(host) || 'empty');
  `);
  assert.match(output.html, /<output id="result">empty<\/output>/);
});

test('outerText replaces the element and merges adjacent text nodes as specified', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    host.appendChild(document.createTextNode('before'));
    const target = document.createElement('span');
    target.textContent = 'old';
    host.appendChild(target);
    host.appendChild(document.createTextNode('after'));
    document.body.appendChild(host);
    target.outerText = 'mid\\nlines';
    report('result', structure(host));
    report('gone', String(!target.parentNode && !host.contains(target)));
  `);
  // Spec steps 7 and 8 merge across the replaced position in both directions.
  assert.match(output.html, /<output id="result">text:beforemid\|br\|text:linesafter<\/output>/);
  assert.match(output.html, /<output id="gone">true<\/output>/);
});

test('outerText with empty text inserts one empty text node', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    const target = document.createElement('span');
    target.textContent = 'old';
    host.appendChild(target);
    document.body.appendChild(host);
    target.outerText = '';
    report('result', host.childNodes.length + ':' + structure(host));
  `);
  assert.match(output.html, /<output id="result">1:text:<\/output>/);
});

test('outerText without a parent throws NoModificationAllowedError', () => {
  const output = runWorker(`
    ${structureHarness}
    const target = document.createElement('span');
    let name = 'no throw';
    try {
      target.outerText = 'x';
    } catch (error) {
      name = error.name;
    }
    report('result', name);
  `);
  assert.match(output.html, /<output id="result">NoModificationAllowedError<\/output>/);
});

test('innerText getter on a disconnected element answers the descendant text content', () => {
  const output = runWorker(`
    ${structureHarness}
    const detached = document.createElement('div');
    const inner = document.createElement('span');
    inner.textContent = 'inside';
    detached.appendChild(document.createTextNode('a'));
    detached.appendChild(inner);
    detached.appendChild(document.createElement('br'));
    detached.appendChild(document.createTextNode('b'));
    report('result', detached.innerText);
    report('outer', (() => { const o = document.createElement('div'); o.textContent = 'xy'; return o.outerText; })());
  `);
  // 'being rendered' is impossible outside a document, so this is exact spec
  // behavior, never a textContent stand-in for the rendered case.
  assert.match(output.html, /<output id="result">ainsideb<\/output>/);
  assert.match(output.html, /<output id="outer">xy<\/output>/);
});

test('innerText getter on a childless connected element answers empty without layout', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    document.body.appendChild(host);
    report('result', JSON.stringify(host.innerText));
  `);
  assert.match(output.html, /<output id="result">""<\/output>/);
});

test('innerText getter on a connected element with children is an unresolved layout read', () => {
  const output = runWorker(`
    ${structureHarness}
    const host = document.createElement('div');
    host.textContent = 'visible text';
    document.body.appendChild(host);
    report('result', JSON.stringify(host.innerText));
  `);
  const reads = output.measurementReads?.reads ?? [];
  const innerReads = reads.filter((read) => read.api === 'innerText');
  assert.ok(innerReads.length >= 1, `expected an innerText measurement read: ${JSON.stringify(reads)}`);
  assert.ok(innerReads.every((read) => read.status === 'unknown'), 'rendered innerText must stay unknown');
  assert.ok(innerReads.every((read) => typeof read.pendingReason === 'string' && read.pendingReason.length > 0),
    'the unresolved read needs a reason');
  assert.ok((output.measurementReads?.nonFiniteAnswers?.apis?.innerText ?? 0) >= 1,
    'the fabricated answer must taint the screen like other unknown layout reads');
  // Never a textContent stand-in: the withheld answer is not the element text.
  assert.match(output.html, /<output id="result">""<\/output>/);
});
