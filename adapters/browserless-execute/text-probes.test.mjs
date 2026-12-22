import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const worker = path.join(here, 'worker.mjs');

function runWorker(script, feedback) {
  const temp = mkdtempSync(path.join(tmpdir(), 'dui-text-probe-'));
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
  let input;
  if (feedback) {
    const measurements = path.join(temp, 'measurements.json');
    writeFileSync(measurements, JSON.stringify(feedback.measurements));
    args.push('--measurements', measurements);
    if (feedback.reply) args.push('--resize-measurement');
    const reply = Buffer.from(JSON.stringify(feedback.reply ?? {}));
    input = Buffer.alloc(reply.length + 4);
    input.writeUInt32BE(reply.length);
    reply.copy(input, 4);
  }
  try {
    const run = spawnSync(process.execPath, args, { input, timeout: 30_000 });
    assert.equal(run.status, 0, `worker failed\nstdout:\n${run.stdout}\nstderr:\n${run.stderr}`);
    if (feedback?.reply) feedback.request = JSON.parse(run.stdout.subarray(4, 4 + run.stdout.readUInt32BE()).toString());
    return JSON.parse(readFileSync(out, 'utf8'));
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

function measurePhrases(count) {
  return runWorker(`
    const probe = document.createElement('span');
    probe.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-1000px';
    document.body.appendChild(probe);
    for (let i = 0; i < ${count}; i++) {
      probe.textContent = 'a' + i + ' b' + i;
      probe.getBoundingClientRect();
    }
  `);
}

test('shared separators precede speculative words under the glyph run cap', () => {
  const output = measurePhrases(120);
  const runs = output.textProbes.texts;
  assert.equal(runs.length, 256);
  assert.equal(new Set(runs).size, runs.length);
  for (let i = 0; i < 120; i++) assert.ok(runs.includes(`a${i} b${i}`));
  for (const run of [' ', '\u00a0', 'a0', 'b0']) assert.ok(runs.includes(run));
  assert.equal(output.measurementReads.count, 120);
});

test('observed runs retain priority even when they fill the entire dictionary', () => {
  const { texts } = measurePhrases(256).textProbes;
  assert.deepEqual(texts, Array.from({ length: 256 }, (_, i) => `a${i} b${i}`));
});

test('a single read does not schedule a repeated text probe', () => {
  assert.equal(measurePhrases(1).textProbes, undefined);
});

test('a saturated replay batch asks layout for the live string and shared separators', () => {
  const feedback = {
    measurements: { round: 1, probePaths: ['/html[1]/body[1]/span[1]'],
      probeTexts: Array.from({ length: 256 }, (_, i) => i === 255 ? "late phrase" : String(i)) },
    reply: { 'new phrase': { x: 0, y: -100, width: 55, height: 14 },
      '\u00a0': { x: 0, y: -100, width: 3.5, height: 14 } },
  };
  const output = runWorker(`
    const probe = document.createElement('span');
    probe.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-100px';
    document.body.appendChild(probe);
    for (const text of ['new phrase', '\u00a0', 'unmeasured']) {
      probe.textContent = text;
      probe.getBoundingClientRect();
    }
  `, feedback);
  const runs = feedback.request.probeTexts;
  assert.equal(runs.length, 256);
  for (const run of ['new phrase', ' ', '\u00a0', 'late']) assert.ok(runs.includes(run));
  assert.deepEqual(output.measurementReads.reads.map(read => read.answer?.width), [55, 3.5, undefined]);
});

test('aligned partial rectangles retain unknown coordinates and diagnostics', () => {
  const xpath = '/html[1]/body[1]/div[1]';
  for (const [prior, size, expected] of [
    [xpath, { width: 110, height: 43 }, '110/43'],
    [xpath, { width: 110 }, 'NaN/NaN'],
    ['/different', { width: 110, height: 43 }, 'NaN/NaN'],
  ]) {
    const output = runWorker(`
      const el = document.createElement('div');
      document.body.appendChild(el);
      const r = el.getBoundingClientRect();
      el.textContent = 'read=' + [r.width,r.height,r.x,r.y,r.top,r.left,r.bottom,r.right].join('/');
    `, { measurements: { round: 1, lookups: [{ xpath: prior, settledXpath: xpath }],
      boxes: { [xpath]: { sizeOnly: true, rectSize: size } } } });
    assert.ok(JSON.stringify(output).includes('read=' + expected + '/NaN/NaN/NaN/NaN/NaN/NaN'));
    assert.equal(output.measurementReads.reads[0].status, 'unknown');
  }
});

test('a partial client width requires an aligned live measurement after mutation', () => {
  const xpath = '/html[1]/body[1]/div[1]';
  for (const [prior, reply, expected] of [
    [xpath, { sizeOnly: true, clientWidth: 77 }, '77'],
    [xpath, { sizeOnly: true }, 'NaN'],
    ['/different', null, 'NaN'],
  ]) {
    const feedback = { measurements: { round: 1, lookups: [{ xpath: prior, settledXpath: xpath }],
      boxes: { [xpath]: { sizeOnly: true, clientWidth: 110 } } }, reply: reply && { [xpath]: reply } };
    const output = runWorker(`
      const el = document.createElement('div');
      document.body.appendChild(el);
      el.style.width = '77px';
      el.textContent = 'read=' + [el.clientWidth, el.clientHeight, el.getBoundingClientRect().width].join('/');
    `, feedback);
    assert.ok(JSON.stringify(output).includes('read=' + expected + '/NaN/NaN'));
    if (reply) assert.equal(feedback.request.rectanglePath, xpath);
  }
});

test('SVG bounds resolve axis commands locally and transform only descendants', () => {
  const output = runWorker(`
    document.body.innerHTML = '<svg><g transform="translate(100 90)"><path transform="translate(3 5)" d="M0.5,0 V0.5 H380.5 V0"/></g><path d="m10 20 h5 -12 v-4 10 z l1 -2"/></svg>';
    const [group, axis, relative] = document.querySelectorAll('g,path');
    const box = el => { const b = el.getBBox(); return [b.x,b.y,b.width,b.height].join('/'); };
    document.body.setAttribute('data-bounds', [box(group),box(axis),box(relative)].join('|'));
  `);
  assert.ok(JSON.stringify(output).includes('3.5/5/380/0.5|0.5/0/380/0.5|3/16/12/10'));
});

test('live size snapshots preserve child index gaps and published indices', () => {
  const xpath = '/html[1]/body[1]/div[1]';
  const feedback = { measurements: { round: 1, lookups: [{ xpath, settledXpath: xpath }],
    boxes: { [xpath]: { sizeOnly: true, clientHeight: 88 } } },
    reply: { [xpath]: { sizeOnly: true, clientWidth: 60, clientHeight: 73 } } };
  const output = runWorker(`
    const el = document.createElement('div');
    el.innerHTML = '<b>first</b><!--gap--><i>last</i>';
    document.body.appendChild(el);
    document.body.setAttribute('data-size', String(el.clientHeight));
  `, feedback);
  const indices = tree => tree.children.find(c => c.tag === 'body').children
    .find(c => c.tag === 'div').children.map(c => c.childIndex);
  assert.deepEqual(indices(feedback.request.tree), [undefined, 2]);
  assert.deepEqual(indices(output.tree), [0, 2]);
  assert.equal(output.measurementReads.reads[0].answer, 73);
});

test('a queued observer shares client geometry only until its document changes', () => {
  const xpath = '/html[1]/body[1]/div[1]';
  const resize = { contentWidth: 77, contentHeight: 23, paddingLeft: 0, paddingTop: 0, borderWidth: 77, borderHeight: 23 };
  for (const mutate of [false, true]) {
    const feedback = { measurements: { round: 2, compactFeedback: true,
      lookups: [{ xpath, settledXpath: xpath }, { xpath, settledXpath: xpath, registration: 1, deliveryTime: true }],
      boxes: { [xpath]: { sizeOnly: true, clientWidth: 110 } } },
      reply: { [xpath]: { sizeOnly: true, clientWidth: 77, resize } } };
    const output = runWorker(`
      const el = document.createElement('div');
      document.body.appendChild(el);
      new ResizeObserver(() => document.title = 'delivered').observe(el);
      window.widthAtRead = el.clientWidth;
      if (${mutate}) el.style.width = '88px';
    `, feedback);
    assert.deepEqual(feedback.request.targets, [xpath]);
    const reads = output.measurementReads.reads;
    assert.equal(reads.find(r => r.api === 'clientWidth').answer, 77);
    assert.equal(reads.find(r => r.api === 'ResizeObserver').status, mutate ? 'unknown' : 'known');
  }
});

test('single SVG text runs retain nested span origin, font size and central baseline', () => {
  const output = runWorker(`
    document.body.innerHTML = '<svg><text x="1" y="3"><tspan y="20" font-size="10"><tspan x="7" dominant-baseline="central">Apr 1</tspan></tspan></text></svg>';
    const b = document.querySelector('text').getBBox();
    document.body.setAttribute('data-run', [b.x,b.y,b.height].join('/'));
  `);
  assert.ok(JSON.stringify(output).includes('7/14/12'));
});
