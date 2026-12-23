// The clock and the randomness an application can read are fixed (AGENTS.md, product constraint 9).
import assert from 'node:assert/strict';
import test from 'node:test';
import { defaultNow } from './clock.mjs';
import { evaluateInDocument } from './test-support/run-worker.mjs';

test('the time origin is the fixed instant that Date.now() starts from', () => {
  assert.deepEqual(evaluateInDocument('return [performance.timeOrigin, Date.now()];'), [defaultNow, defaultNow]);
});
