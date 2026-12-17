import test from 'node:test';
import assert from 'node:assert/strict';
import { createMemoryCheckpoint } from './memory-checkpoint.mjs';

function fixture(cap, onTurn = () => {}) {
  const events = [], entries = [], failures = [];
  const check = createMemoryCheckpoint(
    cap, () => events.push('collect'),
    async () => { events.push('turn'); await onTurn(); },
    entries, entry => failures.push(entry),
  );
  return { events, entries, failures, check };
}

test('under budget keeps every host turn and always measures after collection', async () => {
  const { events, entries, failures, check } = fixture(Number.MAX_SAFE_INTEGER);
  for (const name of ['first', 'second']) {
    const entry = await check(name);
    assert.equal(entry.checkpoint, name);
    assert.equal(entry.measuredBytes, entry.heapBytes + entry.externalBytes);
    assert.equal(entries.at(-1), entry);
    assert.deepEqual(events.splice(0), ['turn', 'turn', 'collect', 'turn']);
  }
  assert.equal(entries.length, 2);
  assert.deepEqual(failures, []);
});

test('under pressure keeps all collection opportunities and reports once after the last turn', async () => {
  const { events, failures, check } = fixture(1);
  const entry = await check('limited');
  assert.deepEqual(events, ['collect', 'turn', 'collect', 'turn', 'collect', 'turn']);
  assert.deepEqual(failures, [entry]);
  assert.equal(entry.capBytes, 1);
});

test('without a configured cap no sample or event is added', async () => {
  const { events, entries, check } = fixture(0);
  assert.equal(await check('unused'), null);
  assert.deepEqual(events, []);
  assert.deepEqual(entries, []);
});

test('external pressure during the first turn triggers both remaining collections', async () => {
  let buffer;
  const { events, failures, check } = fixture(32 * 1024 * 1024, () => {
    buffer ??= new Uint8Array(32 * 1024 * 1024);
  });
  const entry = await check('after-allocation');
  assert.deepEqual(events, ['turn', 'collect', 'turn', 'collect', 'turn']);
  assert.ok(entry.externalBytes >= buffer.byteLength);
  assert.deepEqual(failures, [entry]);
});
