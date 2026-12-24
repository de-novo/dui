import assert from 'node:assert/strict';
import test from 'node:test';
import { evaluateInDocument } from './test-support/run-worker.mjs';

const read = 'const read = async (message) => [message.headers.get("content-type"), await message.text()];';

test('a form is sent as multipart with a fixed boundary', () => {
  const [request, response] = evaluateInDocument(`${read}
    const form = new FormData();
    form.append('say "hi"\\n', 'one\\ntwo');
    form.append('file', new File(['h\\u00e9'], 'a".txt', { type: 'text/plain' }));
    form.append('blob', new Blob([new Uint8Array([122])]));
    return [await read(new Request('/upload', { method: 'POST', body: form })), await read(new Response(form))];`);
  const boundary = '----dui-form-boundary';
  assert.deepEqual(request, [`multipart/form-data; boundary=${boundary}`, [
    `--${boundary}`, 'Content-Disposition: form-data; name="say %22hi%22%0D%0A"', '', 'one\r\ntwo',
    `--${boundary}`, 'Content-Disposition: form-data; name="file"; filename="a%22.txt"', 'Content-Type: text/plain', '', 'hé',
    `--${boundary}`, 'Content-Disposition: form-data; name="blob"; filename="blob"', 'Content-Type: application/octet-stream', '', 'z',
    `--${boundary}--`, '',
  ].join('\r\n')]);
  assert.deepEqual(response, request);
});

test('the boundary is not part of what the form holds, and Node reads the form back', () => {
  const [type, entries, empty] = evaluateInDocument(`
    const form = new FormData();
    form.append('a', 'x----dui-form-boundary-x');
    const response = new Response(form);
    const type = response.headers.get('content-type');
    return [type, [...await response.formData()], await new Response(new FormData()).text()];`);
  assert.equal(type, 'multipart/form-data; boundary=----dui-form-boundary--');
  assert.deepEqual(entries, [['a', 'x----dui-form-boundary-x']]);
  assert.equal(empty, '------dui-form-boundary--\r\n');
});

test('blobs and parameters keep their bytes and types, and a given type wins', () => {
  assert.deepEqual(evaluateInDocument(`${read}
    return [
      await read(new Response(new Blob(['b'], { type: 'x/y' }))),
      await read(new Response(new Blob(['c']))),
      await read(new Request('/x', { method: 'POST', body: new URLSearchParams('a=1&b=2') })),
      await read(new Request('/x', { method: 'POST', body: new Blob(['d'], { type: 'x/y' }), headers: { 'content-type': 'z/z' } })),
      await read(new Response('text')),
      new Response('').constructor === Response && new Request('/x').constructor === Request,
    ];`), [
    ['x/y', 'b'], [null, 'c'], ['application/x-www-form-urlencoded;charset=UTF-8', 'a=1&b=2'], ['z/z', 'd'],
    ['text/plain;charset=UTF-8', 'text'], true,
  ]);
});

test('a response and a request give the document its own blobs and forms', () => {
  assert.deepEqual(evaluateInDocument(`
    const form = new FormData();
    form.append('text', 'one');
    form.append('file', new File(['h\\u00e9'], 'a.txt', { type: 'text/plain' }));
    const blob = await new Response('abc', { headers: { 'content-type': 'x/y' } }).blob();
    const sent = await new Request('/x', { method: 'POST', body: 'def' }).blob();
    const read = await new Response(form).formData();
    const file = read.get('file');
    const again = new FormData();
    again.append('blob', blob);
    const used = new Response('');
    await used.text();
    return {
      blobs: [blob instanceof Blob, blob.type, blob.size, await blob.text(), sent instanceof Blob, sent.type],
      form: [read instanceof FormData, read.get('text'), file instanceof File, file.name, file.type, await file.text()],
      reused: again.get('blob') instanceof File,
      failures: [await used.blob().catch((error) => error.name), await new Response('x').formData().catch((error) => error.name)],
      names: [Response.prototype.blob.name, Request.prototype.formData.name, Response.prototype.blob.length],
    };`), {
    blobs: [true, 'x/y', 3, 'abc', true, 'text/plain;charset=utf-8'],
    form: [true, 'one', true, 'a.txt', 'text/plain', 'hé'],
    reused: true,
    failures: ['TypeError', 'TypeError'],
    names: ['blob', 'formData', 0],
  });
});
