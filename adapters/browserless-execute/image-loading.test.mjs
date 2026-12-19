import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

const here = path.dirname(fileURLToPath(import.meta.url));
const worker = path.join(here, 'worker.mjs');

const crcTable = Array.from({ length: 256 }, (_, index) => {
  let value = index;
  for (let bit = 0; bit < 8; bit += 1) {
    value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
  }
  return value >>> 0;
});
function crc32(bytes) {
  let value = 0xffffffff;
  for (const byte of bytes) value = crcTable[(value ^ byte) & 0xff] ^ (value >>> 8);
  return (value ^ 0xffffffff) >>> 0;
}
function pngChunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}
function pngImage(width, height) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;
  const rows = [];
  for (let y = 0; y < height; y += 1) {
    rows.push(Buffer.from([0]), Buffer.alloc(width * 4, 255));
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', zlib.deflateSync(Buffer.concat(rows))),
    pngChunk('IEND', Buffer.alloc(0)),
  ]);
}

function runWorker({ files, script = '', body = '' }) {
  const temp = mkdtempSync(path.join(tmpdir(), 'dui-image-runtime-'));
  const root = path.join(temp, 'root');
  mkdirSync(root, { recursive: true });
  for (const [name, bytes] of Object.entries(files)) writeFileSync(path.join(root, name), bytes);
  const htmlPath = path.join(root, 'index.html');
  writeFileSync(htmlPath, `<!doctype html><html><head><meta charset="utf-8"></head><body>${body}<script type="module">${script}</script></body></html>`);
  const out = path.join(temp, 'result.json');
  const run = spawnSync(process.execPath, [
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
  ], { encoding: 'utf8', timeout: 30_000 });
  assert.equal(run.status, 0, `worker failed\nstdout:\n${run.stdout}\nstderr:\n${run.stderr}`);
  return { temp, output: JSON.parse(readFileSync(out, 'utf8')) };
}

test('a detached same-origin image loads and can drive insertion of a visible image', () => {
  const png = pngImage(2, 3);
  const script = `
    let detachedLoads = 0;
    const detached = new Image();
    detached.onload = () => {
      detachedLoads += 1;
      if (detached.naturalWidth === 2 && detached.naturalHeight === 3) {
        const visible = document.createElement('img');
        visible.src = '/red.png';
        visible.width = detached.naturalWidth;
        visible.height = detached.naturalHeight;
        document.body.appendChild(visible);
      }
    };
    detached.src = '/red.png';
    setTimeout(() => document.body.setAttribute('data-detached-loads', String(detachedLoads)), 10);
  `;
  const { output } = runWorker({ files: { 'red.png': png }, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.equal(output.settled, true);
  const connected = output.images.filter(image => image.connected);
  const detached = output.images.filter(image => !image.connected);
  assert.equal(connected.length, 1);
  assert.equal(detached.length, 1);
  assert.equal(detached[0].status, 'loaded');
  assert.equal(detached[0].naturalWidth, 2);
  assert.equal(detached[0].naturalHeight, 3);
  assert.match(output.html, /<img[^>]+width="2"[^>]+height="3"/);
  assert.match(output.html, /data-detached-loads="1"/);
  const requested = output.network.answered.filter(entry => entry.type === 'img' && entry.url.endsWith('/red.png'));
  assert.equal(requested.length, 1);
});

test('a detached setAttribute image write starts loading', () => {
  const png = pngImage(6, 7);
  const script = `
    let loads = 0;
    const image = document.createElement('img');
    image.addEventListener('load', () => { loads += 1; });
    image.setAttribute('src', '/red.png');
    setTimeout(() => document.body.setAttribute('data-attribute-loads', String(loads)), 10);
  `;
  const { output } = runWorker({ files: { 'red.png': png }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].connected, false);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 6);
  assert.equal(output.images[0].naturalHeight, 7);
  assert.match(output.html, /data-attribute-loads="1"/);
});

test('decode resolves after a detached image load', () => {
  const png = pngImage(8, 9);
  const script = `
    const image = new Image();
    image.src = '/red.png';
    image.decode().then(
      () => document.body.setAttribute('data-decode', 'resolved'),
      (error) => document.body.setAttribute('data-decode', 'rejected:' + error.name),
    );
  `;
  const { output } = runWorker({ files: { 'red.png': png }, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.match(output.html, /data-decode="resolved"/);
});

test('decode rejects for an unavailable image', () => {
  const script = `
    const image = new Image();
    image.decode().then(
      () => document.body.setAttribute('data-decode-unavailable', 'resolved'),
      (error) => document.body.setAttribute('data-decode-unavailable', error.name),
    );
  `;
  const { output } = runWorker({ files: {}, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.equal(output.settled, true);
  assert.match(output.html, /data-decode-unavailable="EncodingError"/);
});

test('a detached image whose remote response is unavailable stays pending with a reason', () => {
  const script = `
    const image = new Image();
    image.src = 'https://media.example/missing.png';
  `;
  const { output } = runWorker({ files: {}, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].connected, false);
  assert.equal(output.images[0].status, 'pending');
  assert.equal(output.images[0].complete, false);
  assert.match(output.images[0].reason, /no recorded remote response/);
  const pending = output.network.pending.filter(entry => entry.type === 'img' && entry.url === 'https://media.example/missing.png');
  assert.equal(pending.length, 1);
  assert.match(pending[0].reason, /no recorded remote response/);
});

test('detached data-url images load with their intrinsic size', () => {
  const png = pngImage(4, 5);
  const script = `
    const image = new Image();
    image.src = 'data:image/png;base64,${png.toString('base64')}';
    image.onload = () => document.body.setAttribute('data-data-url-size', image.naturalWidth + 'x' + image.naturalHeight);
  `;
  const { output } = runWorker({ files: {}, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 4);
  assert.equal(output.images[0].naturalHeight, 5);
  assert.match(output.html, /data-data-url-size="4x5"/);
});

test('generated lossy lossless and extended WebP images expose their intrinsic dimensions', () => {
  const variants = [
    ['lossy.webp', 'UklGRkoAAABXRUJQVlA4ID4AAABQAwCdASolABcAPpFGnkslo6KhpWgAsBIJZwDO3oAAK/fDcAD+15X/9izlsC8f/+YJ/Lr5dcq9XQEIgAAAAA==', 37, 23],
    ['lossless.webp', 'UklGRh4AAABXRUJQVlA4TBEAAAAvEoACAAdQ2lIUpf+BiOh/AAA=', 19, 11],
    ['extended.webp', 'UklGRnIAAABXRUJQVlA4WAoAAAAQAAAAKAAAEAAAQUxQSAoAAAABB1DAiAhERP8DVlA4IEIAAACwAwCdASopABEAPpFGnkslo6KhpWgAsBIJZwDQvoAAIV/Aa5WEQAD+68iZ/0KNlExT//0mz/kGf+Js+PEWa6pAAAA=', 41, 17],
  ];
  const files = Object.fromEntries(variants.map(([name, base64]) => [name, Buffer.from(base64, 'base64')]));
  const body = variants.map(([name]) => `<img src="/${name}">`).join('');
  const { output } = runWorker({ files, body });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, variants.length);
  for (const [index, [name,, width, height]] of variants.entries()) {
    assert.equal(output.images[index].url, `https://generated.example/${name}`);
    assert.equal(output.images[index].status, 'loaded');
    assert.equal(output.images[index].naturalWidth, width, name);
    assert.equal(output.images[index].naturalHeight, height, name);
    assert.equal(output.images[index].reason, 'loaded');
  }
});
