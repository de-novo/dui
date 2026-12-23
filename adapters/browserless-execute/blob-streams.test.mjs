import assert from 'node:assert/strict';
import test from 'node:test';
import { evaluateInDocument } from './test-support/run-worker.mjs';

test('a blob streams its bytes', () => {
  assert.deepEqual(evaluateInDocument(`
    const chunks = async (blob) => {
      const reader = blob.stream().getReader();
      const sizes = [];
      for (let part = await reader.read(); !part.done; part = await reader.read()) sizes.push(part.value.byteLength);
      return sizes;
    };
    const blob = new Blob(['abc', new Uint8Array([100])]);
    const partial = await blob.stream().getReader({ mode: 'byob' }).read(new Uint8Array(2));
    return {
      text: await new Response(blob.stream()).text(),
      again: await new Response(blob.stream()).text(),
      piped: await new Response(new File(['zip'], 'a').stream().pipeThrough(new CompressionStream('gzip'))
        .pipeThrough(new DecompressionStream('gzip'))).text(),
      sliced: await new Response(blob.slice(1, 3).stream()).text(),
      partial: [...partial.value],
      sizes: [await chunks(new Blob([])), await chunks(new Blob([new Uint8Array(150_000)]))],
      is: blob.stream() instanceof ReadableStream,
      illegal: (() => { try { Blob.prototype.stream.call({}); } catch (error) { return error instanceof TypeError; } })(),
    };`), {
    text: 'abcd', again: 'abcd', piped: 'zip', sliced: 'bc', partial: [97, 98],
    sizes: [[], [65536, 65536, 18928]], is: true, illegal: true,
  });
});
