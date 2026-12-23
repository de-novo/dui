import assert from 'node:assert/strict';
import test from 'node:test';
import { defaultNow } from './clock.mjs';
import { renderOnServer } from './test-support/run-worker.mjs';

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
  assert.equal(report.error, undefined, JSON.stringify(report.error));
  assert.ok(report.metrics.wallMs > 0, 'the accounting keeps the real clock');
  return JSON.parse(report.html);
};

test('a server entry reads the fixed clock and seeded randomness', () => {
  const first = render();
  assert.deepEqual(first.times, [defaultNow, defaultNow, 0, 0, '1/1/2025', 0]);
  assert.equal(first.hardware, 8);
  assert.deepEqual(first.elapsed, [[0, 0], '0']);
  assert.deepEqual(render(), first);
});
