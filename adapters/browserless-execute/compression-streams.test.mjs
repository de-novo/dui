import assert from 'node:assert/strict';
import test from 'node:test';
import { evaluateInDocument, renderOnServer } from './test-support/run-worker.mjs';

// A reader that waits for a timer between two pieces must not stop the clock it waits for.
const compressing = `
  const order = [];
  const pass = async (Stream, bytes) => new Uint8Array(await new Response(
    new Response(bytes).body.pipeThrough(new Stream('gzip'))).arrayBuffer());
  const timers = new Promise((resolve) => {
    let left = 20;
    const step = () => (left-- ? setTimeout(step, 1) : resolve(order.push('timers')));
    step();
  });
  const packed = await pass(CompressionStream, new Uint8Array(20_000_000));
  order.push('packed');
  await timers;
  const reader = new Response(packed).body.pipeThrough(new DecompressionStream('gzip')).getReader();
  let size = 0;
  for (let part = await reader.read(); !part.done; part = await reader.read()) {
    size += part.value.byteLength;
    if (size < 100_000) await new Promise((resolve) => setTimeout(resolve, 5));
  }
  const failures = await Promise.all([
    pass(DecompressionStream, packed.subarray(0, 100)), pass(DecompressionStream, new Uint8Array(30)),
    new Response(new ReadableStream({ start: (controller) => { controller.enqueue(5); controller.close(); } })
      .pipeThrough(new CompressionStream('gzip'))).arrayBuffer(),
  ].map((result) => result.then(() => null, (error) => error.name)));
  const format = (() => { try { return new CompressionStream('none'); } catch (error) { return error.name; } })();
  const values = { order, size, failures, format, name: CompressionStream.name, tag: String(new CompressionStream('deflate')) };`;
const expected = {
  order: ['packed', 'timers'], size: 20_000_000, failures: ['TypeError', 'TypeError', 'TypeError'], format: 'TypeError',
  name: 'CompressionStream', tag: '[object CompressionStream]',
};

test('time stands still while a document compresses', () => {
  assert.deepEqual(evaluateInDocument(`${compressing} return values;`), expected);
});

test('time stands still while a server entry compresses', () => {
  const report = renderOnServer(`exports.handler = async (_, res) => { ${compressing} res.end(JSON.stringify(values)); };`);
  assert.equal(report.error, undefined);
  assert.deepEqual(JSON.parse(report.html), expected);
});
