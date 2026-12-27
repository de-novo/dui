import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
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

function losslessWebpHeader(width, height) {
  const payload = Buffer.alloc(5);
  payload[0] = 0x2f;
  payload.writeUInt32LE(((height - 1) << 14) | (width - 1), 1);
  const chunkSize = Buffer.alloc(4);
  chunkSize.writeUInt32LE(payload.length);
  const padding = Buffer.alloc(payload.length % 2);
  const riffSize = Buffer.alloc(4);
  riffSize.writeUInt32LE(4 + 8 + payload.length + padding.length);
  return Buffer.concat([
    Buffer.from('RIFF', 'ascii'),
    riffSize,
    Buffer.from('WEBPVP8L', 'ascii'),
    chunkSize,
    payload,
    padding,
  ]);
}

function webpWithUnknownChunk(bytes) {
  const payload = Buffer.from([1, 2, 3]);
  const size = Buffer.alloc(4);
  size.writeUInt32LE(payload.length);
  const unknown = Buffer.concat([
    Buffer.from('zzzz', 'ascii'),
    size,
    payload,
    Buffer.alloc(payload.length % 2),
  ]);
  const result = Buffer.concat([bytes.subarray(0, 12), unknown, bytes.subarray(12)]);
  result.writeUInt32LE(result.length - 8, 4);
  return result;
}

function runWorker({ files, script = '', body = '', state = null, width = 1024, height = 768 }) {
  const temp = mkdtempSync(path.join(tmpdir(), 'dui-image-runtime-'));
  const root = path.join(temp, 'root');
  mkdirSync(root, { recursive: true });
  for (const [name, bytes] of Object.entries(files)) writeFileSync(path.join(root, name), bytes);
  const htmlPath = path.join(root, 'index.html');
  writeFileSync(htmlPath, `<!doctype html><html><head><meta charset="utf-8"></head><body>${body}<script type="module">${script}</script></body></html>`);
  const out = path.join(temp, 'result.json');
  const args = [
    '--experimental-vm-modules',
    '--battery-saver-mode',
    worker,
    '--html', htmlPath,
    '--base-url', 'https://generated.example/',
    '--root', root,
    '--out', out,
    '--width', String(width),
    '--height', String(height),
    '--fixed-now', '1700000000000',
    '--seed', '7',
  ];
  if (state) {
    const statePath = path.join(temp, 'state.json');
    writeFileSync(statePath, JSON.stringify(state));
    args.push('--state-json', statePath);
  }
  try {
    const run = spawnSync(process.execPath, args, { encoding: 'utf8', timeout: 30_000 });
    assert.equal(run.status, 0, `worker failed\nstdout:\n${run.stdout}\nstderr:\n${run.stderr}`);
    return { output: JSON.parse(readFileSync(out, 'utf8')) };
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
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

test('a delayed detached source write advances the mutation-quiet clock', () => {
  const png = pngImage(2, 2);
  const script = `
    const image = new Image();
    setTimeout(() => { image.src = '/red.png'; }, 10);
  `;
  const { output } = runWorker({ files: { 'red.png': png }, script });
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.settle.virtualTime, 510);
  assert.equal(output.settle.quietMs, 500);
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

test('only the last synchronous source write reaches the request ledger', () => {
  const png = pngImage(3, 2);
  const script = `
    const image = new Image();
    image.src = '/never-requested.png';
    image.src = '/red.png';
  `;
  const { output } = runWorker({ files: { 'red.png': png }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].currentSrc, 'https://generated.example/red.png');
  const every = [...output.network.answered, ...output.network.pending, ...output.network.failed];
  assert.equal(every.some(entry => entry.url.includes('never-requested.png')), false);
});

test('a detached declared failure fires error and rejects decode', () => {
  const script = `
    let errors = 0;
    const image = new Image();
    image.addEventListener('error', () => { errors += 1; });
    image.src = '/broken.png';
    image.decode().then(
      () => document.body.setAttribute('data-decode-error', 'resolved'),
      (error) => document.body.setAttribute('data-decode-error', error.name),
    );
    setTimeout(() => document.body.setAttribute('data-image-errors', String(errors)), 10);
  `;
  const state = { environment: { resources: { '/broken.png': 'failed' } } };
  const { output } = runWorker({ files: {}, script, state });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'failed');
  assert.equal(output.images[0].reason, 'declared-failure');
  assert.equal(output.images[0].complete, true);
  assert.match(output.html, /data-image-errors="1"/);
  assert.match(output.html, /data-decode-error="EncodingError"/);
  const failed = output.network.failed.filter(entry => entry.type === 'img' && entry.url === '/broken.png');
  assert.equal(failed.length, 1);
});

test('a detached srcset write selects a density candidate and requests it', () => {
  const one = pngImage(12, 13);
  const two = pngImage(24, 26);
  const script = `
    const image = new Image();
    image.srcset = '/one.png 1x, /two.png 2x';
  `;
  const { output } = runWorker({ files: { 'one.png': one, 'two.png': two }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].connected, false);
  assert.equal(output.images[0].srcset, '/one.png 1x, /two.png 2x');
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 12);
  assert.equal(output.images[0].naturalHeight, 13);
  assert.equal(output.images[0].currentSrc, 'https://generated.example/one.png');
  const every = [...output.network.answered, ...output.network.pending, ...output.network.failed];
  assert.equal(every.filter(entry => entry.type === 'img').length, 1);
  assert.equal(every.some(entry => entry.url.includes('two.png')), false);
});

test('a srcset image keeps the src default as the 1x candidate', () => {
  const one = pngImage(10, 11);
  const two = pngImage(20, 22);
  const script = `
    const image = new Image();
    image.src = '/one.png';
    image.srcset = '/two.png 2x';
  `;
  const { output } = runWorker({ files: { 'one.png': one, 'two.png': two }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 10);
  assert.equal(output.images[0].naturalHeight, 11);
  assert.equal(output.images[0].currentSrc, 'https://generated.example/one.png');
  const every = [...output.network.answered, ...output.network.pending, ...output.network.failed];
  assert.equal(every.filter(entry => entry.type === 'img').length, 1);
  assert.equal(every.some(entry => entry.url.includes('two.png')), false);
});

test('a bare srcset candidate wins over the src default at the same density', () => {
  const primary = pngImage(14, 15);
  const fallback = pngImage(28, 30);
  const script = `
    const image = new Image();
    image.src = '/fallback.png';
    image.srcset = '/primary.png';
  `;
  const { output } = runWorker({ files: { 'primary.png': primary, 'fallback.png': fallback }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 14);
  assert.equal(output.images[0].naturalHeight, 15);
  assert.equal(output.images[0].currentSrc, 'https://generated.example/primary.png');
});

test('an invalid srcset candidate leaves the src default available', () => {
  const fallback = pngImage(16, 17);
  const script = `
    const image = new Image();
    image.src = '/fallback.png';
    image.srcset = '/bad.png 1.x';
  `;
  const { output } = runWorker({ files: { 'fallback.png': fallback }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 16);
  assert.equal(output.images[0].naturalHeight, 17);
  assert.equal(output.images[0].currentSrc, 'https://generated.example/fallback.png');
  const every = [...output.network.answered, ...output.network.pending, ...output.network.failed];
  assert.equal(every.some(entry => entry.url.includes('bad.png')), false);
});

test('width descriptors use the proven sizes length', () => {
  const small = pngImage(30, 31);
  const large = pngImage(60, 62);
  const script = `
    const image = new Image();
    image.sizes = '300px';
    image.srcset = '/small.png 300w, /large.png 600w';
  `;
  const { output } = runWorker({ files: { 'small.png': small, 'large.png': large }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 30);
  assert.equal(output.images[0].naturalHeight, 31);
  assert.equal(output.images[0].currentSrc, 'https://generated.example/small.png');
  const every = [...output.network.answered, ...output.network.pending, ...output.network.failed];
  assert.equal(every.filter(entry => entry.type === 'img').length, 1);
  assert.equal(every.some(entry => entry.url.includes('large.png')), false);
});

test('width descriptors evaluate simple width media conditions', () => {
  const small = pngImage(20, 21);
  const large = pngImage(80, 82);
  const script = `
    const image = new Image();
    image.sizes = '(max-width: 500px) 200px, 400px';
    image.srcset = '/small.png 200w, /large.png 800w';
  `;
  const files = { 'small.png': small, 'large.png': large };
  const narrow = runWorker({ files, script, width: 400 }).output;
  assert.equal(narrow.images[0].status, 'loaded');
  assert.equal(narrow.images[0].currentSrc, 'https://generated.example/small.png');
  assert.equal(narrow.images[0].naturalWidth, 20);
  const wide = runWorker({ files, script, width: 1024 }).output;
  assert.equal(wide.images[0].status, 'loaded');
  assert.equal(wide.images[0].currentSrc, 'https://generated.example/large.png');
  assert.equal(wide.images[0].naturalWidth, 40);
  assert.equal(wide.images[0].naturalHeight, 41);
});

test('a width-descriptor size with an unproven length stays unknown', () => {
  const script = `
    const image = new Image();
    image.sizes = '10ch';
    image.srcset = '/small.png 300w';
  `;
  const { output } = runWorker({ files: { 'small.png': pngImage(3, 4) }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'pending');
  assert.equal(output.images[0].reason, 'srcset-selection-unknown');
  assert.equal(output.images[0].currentSrc, '');
  const every = [...output.network.answered, ...output.network.pending, ...output.network.failed];
  assert.equal(every.some(entry => entry.type === 'img'), false);
});

test('a detached lazy image does not request before connection', () => {
  const png = pngImage(5, 4);
  const script = `
    const image = new Image();
    image.setAttribute('loading', 'lazy');
    image.src = '/red.png';
  `;
  const { output } = runWorker({ files: { 'red.png': png }, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'pending');
  assert.equal(output.images[0].reason, 'not-connected');
  assert.equal(output.images[0].complete, false);
  assert.equal(output.images[0].currentSrc, '');
  const every = [...output.network.answered, ...output.network.pending, ...output.network.failed];
  assert.equal(every.some(entry => entry.type === 'img'), false);
});

test('decode rejects when its pending image request is replaced', () => {
  const secondPng = pngImage(7, 6);
  const script = `
    const image = new Image();
    image.src = 'https://media.example/missing.png';
    image.decode().then(
      () => document.body.setAttribute('data-first-decode', 'resolved'),
      (error) => document.body.setAttribute('data-first-decode', error.name),
    );
    setTimeout(() => {
      image.src = '/second.png';
      image.decode().then(
        () => document.body.setAttribute('data-second-decode', 'resolved'),
        (error) => document.body.setAttribute('data-second-decode', 'rejected:' + error.name),
      );
    }, 10);
  `;
  const { output } = runWorker({ files: { 'second.png': secondPng }, script });
  assert.equal(output.settled, true);
  assert.match(output.html, /data-first-decode="EncodingError"/);
  assert.match(output.html, /data-second-decode="resolved"/);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 7);
  assert.equal(output.images[0].naturalHeight, 6);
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

test('an Exif quarter turn exchanges the natural sides of png and jpeg images', () => {
  const exif = (orientation) => Buffer.from([
    0x4d, 0x4d, 0, 0x2a, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, orientation, 0, 0, 0, 0, 0, 0,
  ]);
  const jpeg = (orientation) => {
    const block = Buffer.concat([Buffer.from('Exif\0\0', 'latin1'), exif(orientation)]);
    return Buffer.concat([
      Buffer.from([0xff, 0xd8, 0xff, 0xe1, 0, block.length + 2]), block,
      Buffer.from([0xff, 0xc0, 0, 11, 8, 0, 5, 0, 4, 1, 1, 0x11, 0, 0xff, 0xda, 0, 2, 0xff, 0xd9]),
    ]);
  };
  const plain = pngImage(4, 5);
  const data = exif(8);
  const header = Buffer.alloc(8);
  header.writeUInt32BE(data.length);
  header.write('eXIf', 4, 'latin1');
  // The signature and the IHDR chunk are 33 bytes.
  const png = Buffer.concat([plain.subarray(0, 33), header, data, Buffer.alloc(4), plain.subarray(33)]);
  const files = { 'turned.jpg': jpeg(6), 'half.jpg': jpeg(3), 'upright.jpg': jpeg(1), 'turned.png': png };
  const body = Object.keys(files).map((name) => `<img src="/${name}">`).join('');
  const { output } = runWorker({ files, body });
  assert.deepEqual(
    output.images.map((image) => [image.naturalWidth, image.naturalHeight, image.orientation]),
    [[5, 4, 6], [4, 5, 3], [4, 5, undefined], [5, 4, 8]],
  );
});

test('density-corrected natural dimensions follow the selected pixel density', () => {
  const png = pngImage(5, 7);
  const script = `
    const image = new Image();
    image.srcset = 'data:image/png;base64,${png.toString('base64')} 2x';
    image.onload = () => document.body.setAttribute('data-density-size', image.naturalWidth + 'x' + image.naturalHeight);
  `;
  const { output } = runWorker({ files: {}, script });
  assert.equal(output.settled, true);
  assert.equal(output.images.length, 1);
  assert.equal(output.images[0].status, 'loaded');
  assert.equal(output.images[0].naturalWidth, 2);
  assert.equal(output.images[0].naturalHeight, 3);
  assert.match(output.html, /data-density-size="2x3"/);
});

test('generated lossy lossless and extended WebP images expose their intrinsic dimensions', () => {
  const variants = [
    ['lossy.webp', 'UklGRkoAAABXRUJQVlA4ID4AAABQAwCdASolABcAPpFGnkslo6KhpWgAsBIJZwDO3oAAK/fDcAD+15X/9izlsC8f/+YJ/Lr5dcq9XQEIgAAAAA==', 37, 23],
    ['lossless.webp', 'UklGRh4AAABXRUJQVlA4TBEAAAAvEoACAAdQ2lIUpf+BiOh/AAA=', 19, 11],
    ['extended.webp', 'UklGRnIAAABXRUJQVlA4WAoAAAAQAAAAKAAAEAAAQUxQSAoAAAABB1DAiAhERP8DVlA4IEIAAACwAwCdASopABEAPpFGnkslo6KhpWgAsBIJZwDQvoAAIV/Aa5WEQAD+68iZ/0KNlExT//0mz/kGf+Js+PEWa6pAAAA=', 41, 17],
  ];
  variants.push(['lossless-after-unknown.webp', webpWithUnknownChunk(Buffer.from(variants[1][1], 'base64')).toString('base64'), 19, 11]);
  variants.push(['lossless-short-container.webp', losslessWebpHeader(23, 29).toString('base64'), 23, 29]);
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

test('replacing an image releases only its own pending request', () => {
  for (const keepSecond of [true, false]) {
    const { output } = runWorker({
      files: { 'ok.png': pngImage(2, 3) },
      body: '<img id="a"><img id="b">',
      script: `
        const a = document.querySelector('#a'), b = document.querySelector('#b');
        a.src = b.src = 'https://media.example/stale.png';
        setTimeout(() => {
          a.src = '/ok.png';
          if (!${keepSecond}) b.removeAttribute('src');
        }, 10);
      `,
    });
    const pending = output.network.pending.filter(x => x.url.endsWith('/stale.png'));
    assert.equal(pending.length, keepSecond ? 1 : 0);
    assert.ok(output.network.answered.some(x => x.url.endsWith('/ok.png')));
  }
});
