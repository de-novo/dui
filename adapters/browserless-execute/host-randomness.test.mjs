import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';

// In a process of its own: seeding replaces the random sources of the whole process.
function draw(seed) {
  const run = spawnSync(process.execPath, ['--input-type=module', '-e', `
    import crypto from 'node:crypto';
    import { promisify } from 'node:util';
    import { seedHostRandomness } from ${JSON.stringify(new URL('./host-randomness.mjs', import.meta.url).href)};
    seedHostRandomness(${seed});
    const thrown = (run) => { try { run(); return null; } catch (error) { return error.code; } };
    const part = new Uint16Array(4);
    crypto.randomFillSync(part, 1, 2);
    console.log(JSON.stringify({
      math: Math.random(),
      bytes: crypto.randomBytes(6).toString('hex'),
      later: (await promisify(crypto.randomBytes)(3)).toString('hex'),
      filled: (await promisify(crypto.randomFill)(Buffer.alloc(3))).toString('hex'),
      part: [...part],
      integers: [crypto.randomInt(10), crypto.randomInt(5, 7), await promisify(crypto.randomInt)(5, 6)],
      uuids: [crypto.randomUUID(), crypto.randomUUIDv7?.()],
      web: [[...crypto.getRandomValues(new Uint8Array(3))], [...globalThis.crypto.getRandomValues(new Uint8Array(3))]],
      boundary: new Response(new FormData()).headers.get('content-type'),
      errors: [thrown(() => crypto.randomBytes(-1)), thrown(() => crypto.randomInt(3, 1)), thrown(() => crypto.randomFillSync('x'))],
    }));`], { encoding: 'utf8' });
  assert.equal(run.status, 0, run.stderr);
  return JSON.parse(run.stdout);
}

test('one seed gives one sequence for every random source of the process', () => {
  const first = draw(7);
  const again = draw(7);
  // The time in a version 7 identifier comes from Date, which the worker fixes separately.
  const sameTail = (value) => value?.slice(14);
  assert.equal(sameTail(again.uuids[1]), sameTail(first.uuids[1]));
  first.uuids.length = again.uuids.length = 1;
  assert.deepEqual(again, first);
  assert.notEqual(draw(8).bytes, first.bytes);
});

test('seeded sources keep the ranges, the formats and the errors of Node', () => {
  const { math, bytes, later, filled, part, integers, uuids, boundary, errors } = draw(7);
  assert.ok(math >= 0 && math < 1);
  assert.deepEqual([bytes.length, later.length, filled.length], [12, 6, 6]);
  assert.deepEqual([part[0], part[3]], [0, 0]);
  assert.ok(part[1] !== 0 || part[2] !== 0);
  assert.ok(integers[0] >= 0 && integers[0] < 10 && integers[1] >= 5 && integers[1] < 7);
  assert.equal(integers[2], 5);
  assert.match(uuids[0], /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  if (uuids[1]) assert.match(uuids[1], /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  assert.match(boundary, /^multipart\/form-data; boundary=/);
  assert.deepEqual(errors, ['ERR_OUT_OF_RANGE', 'ERR_OUT_OF_RANGE', 'ERR_INVALID_ARG_TYPE']);
});
