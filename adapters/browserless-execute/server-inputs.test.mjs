import assert from 'node:assert/strict';
import test from 'node:test';
import { defaultNow } from './clock.mjs';
import { renderOnServer } from './test-support/run-worker.mjs';

const rendered = (report) => {
  assert.equal(report.error, undefined, JSON.stringify(report.error));
  return JSON.parse(report.html);
};
const render = () => {
  const report = renderOnServer(`
    const crypto = require('node:crypto');
    const loadedAt = performance.now();
    exports.handler = (_, res) => res.end(JSON.stringify({
      times: [Date.now(), performance.timeOrigin, performance.now() - loadedAt, process.uptime(),
        new Intl.DateTimeFormat('en-US', { timeZone: 'UTC' }).format(), new Event('x').timeStamp],
      hardware: navigator.hardwareConcurrency,
      elapsed: [process.hrtime(process.hrtime()), String(process.hrtime.bigint())],
      random: [Math.random(), crypto.randomUUID(), globalThis.crypto.randomUUID(), crypto.randomBytes(8).toString('hex')],
    }));`);
  assert.ok(report.metrics.wallMs > 0, 'the accounting keeps the real clock');
  return rendered(report);
};

test('a server entry reads the fixed clock and seeded randomness', () => {
  const first = render();
  assert.deepEqual(first.times, [defaultNow, defaultNow, 0, 0, '1/1/2025', 0]);
  assert.equal(first.hardware, 8);
  assert.deepEqual(first.elapsed, [[0, 0], '0']);
  assert.deepEqual(render(), first);
});

test('the timers of a server entry run in virtual time, after the work of the host', () => {
  const report = renderOnServer(`
    const { setTimeout: wait } = require('node:timers/promises');
    const { promisify } = require('node:util');
    const { AsyncLocalStorage } = require('node:async_hooks');
    const crypto = require('node:crypto');
    const fs = require('node:fs');
    const requests = new AsyncLocalStorage();
    setInterval(() => {}, 60_000).unref();
    setInterval(() => {}, 3_600_000);
    exports.handler = (_, res) => requests.run('request', async () => {
      const order = [];
      const note = (name) => order.push(name + '@' + performance.now());
      const timer = (name, ms) => new Promise((resolve) => setTimeout(() => resolve(note(name + ':' + requests.getStore())), ms));
      clearTimeout(Number(setTimeout(() => note('cancelled'), 1)));
      let left = 2;
      await Promise.all([
        timer('hour', 3_000_000), timer('second', 1_000), timer('none'),
        wait(20, 'value').then(note), promisify(setTimeout)(10).then(() => note('promisified')),
        fs.promises.readFile(__filename).then(() => note('file')),
        promisify(crypto.pbkdf2)('a', 'b', 300_000, 64, 'sha512').then(() => note('key')),
        new Promise((resolve) => {
          const interval = setInterval(() => { note('interval'); if (--left === 0) resolve(clearInterval(interval)); }, 5);
        }),
      ]);
      const failed = await wait(5, null, { signal: AbortSignal.timeout(2) }).catch((error) => [error.name, error.cause.name]);
      res.end(JSON.stringify({ order: order.filter((name) => !/^(file|key)/.test(name)), host: order.filter((name) => /^(file|key)/.test(name)).sort(), failed,
        clocks: [Date.now(), process.hrtime([3_000, 5]), process.uptime()] }));
    });`);
  assert.deepEqual(rendered(report), {
    order: ['none:request@1', 'interval@5', 'promisified@10', 'interval@10', 'value@20', 'second:request@1000', 'hour:request@3000000'],
    host: ['file@0', 'key@0'],
    failed: ['AbortError', 'TimeoutError'],
    clocks: [defaultNow + 3_000_002, [0, 1_999_995], 3000.002],
  });
});

test('every clock of a server entry follows its timers', () => {
  const report = renderOnServer(`
    const first = new Event('first');
    exports.handler = (_, res) => setTimeout(() => {
      const later = new Event('later');
      setTimeout(() => res.end(JSON.stringify([
        first.timeStamp, later.timeStamp, later.timeStamp, new Event('last').timeStamp, performance.now(),
        Date.now() - performance.timeOrigin, new Date().getTime() - performance.timeOrigin,
        later instanceof Event, Object.keys(Event.prototype).includes('timeStamp'),
      ])), 250);
    }, 100);`);
  assert.deepEqual(rendered(report), [0, 100, 100, 350, 350, 350, 350, true, true]);
});

test('time stands still while a server entry compresses with zlib', () => {
  const report = renderOnServer(`
    const zlib = require('node:zlib');
    const { promisify } = require('node:util');
    const { pipeline } = require('node:stream/promises');
    const { Readable, Writable } = require('node:stream');
    const bytes = Buffer.alloc(20_000_000, 'text');
    exports.handler = async (_, res) => {
      const at = {};
      const work = async (name, result) => { await result; at[name] = performance.now(); };
      const ticks = setInterval(() => {}, 1);
      const packed = zlib.gzipSync(bytes);
      await work('gzip', promisify(zlib.gzip)(bytes));
      await work('gunzip', promisify(zlib.gunzip)(packed));
      await work('brotli', promisify(zlib.brotliDecompress)(zlib.brotliCompressSync(bytes, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 1 } })));
      await work('stream', pipeline(Readable.from([bytes, bytes]), zlib.createDeflate(), new Writable({ write: (_chunk, _encoding, done) => done() })));
      await work('damaged', promisify(zlib.gunzip)(packed.subarray(0, 100)).catch(() => {}));
      const dropped = zlib.createGzip();
      dropped.write(bytes);
      dropped.destroy();
      await new Promise((resolve) => setTimeout(resolve, 5));
      clearInterval(ticks);
      at.end = performance.now();
      res.end(JSON.stringify(at));
    };`);
  assert.deepEqual(rendered(report), { gzip: 0, gunzip: 0, brotli: 0, stream: 0, damaged: 0, end: 5 });
});

test('a server entry whose timers never end is stopped, unless something else is still due', () => {
  const endless = (body) => renderOnServer(`exports.handler = async (_, res) => { ${body} };`);
  for (const never of [
    'setInterval(() => {}, 1_000); await new Promise(() => {});',
    'const turn = () => setTimeout(turn, 1); turn(); await new Promise(() => {});',
    'const turn = () => setTimeout(() => turn(), 1); turn(); await new Promise(() => {});',
  ]) {
    const report = endless(never);
    assert.equal(report.status, 0);
    assert.equal(report.error?.code, 'endless-timers', JSON.stringify(report.error));
  }
  const answered = endless(`
    let ticks = 0;
    setInterval(() => { ticks += 1; }, 5);
    await new Promise((resolve) => setTimeout(resolve, 4_000));
    res.end(JSON.stringify(ticks));`);
  assert.equal(rendered(answered), 799);
});

test('a response that is still open when its handler returns is read to its end', () => {
  const slow = renderOnServer(`exports.handler = (request, response) => {
    response.write('<p>first</p>');
    setTimeout(() => response.write('<p>second</p>'), 900);
    setTimeout(() => response.end('<p>last</p>'), 45_000);
  };`);
  assert.equal(slow.html, '<p>first</p><p>second</p><p>last</p>');
  assert.equal(slow.diagnostics.unfinishedResponse, undefined);

  const counted = renderOnServer(`exports.handler = (request, response) => {
    let count = 0;
    const timer = setInterval(() => {
      response.write(String(count += 1));
      if (count === 30) { clearInterval(timer); response.end(); }
    }, 100);
  };`);
  assert.match(counted.html, /^123.*2930$/);
  assert.equal(counted.diagnostics.unfinishedResponse, undefined);
});

test('a response that never ends is told', () => {
  for (const rest of ['', 'setInterval(() => {}, 50);']) {
    const { html, status, error, diagnostics } = renderOnServer(`exports.handler = (request, response) => {
      response.write('<p>first</p>');
      ${rest}
    };`);
    assert.deepEqual({ html, status, error, unfinished: diagnostics.unfinishedResponse }, {
      html: '<p>first</p>', status: 200, error: undefined, unfinished: true,
    });
  }
});
