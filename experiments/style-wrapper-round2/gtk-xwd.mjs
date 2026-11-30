import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { decodePng } from '../renderer-geometry-visible/png.mjs';

export const DEFAULT_VIEWPORTS = [
  [390, 844],
  [1440, 920],
];
export const DEFAULT_SCALES = [1, 2];

export function decodeXwd(xwd) {
  const buffer = Buffer.isBuffer(xwd) ? xwd : Buffer.from(xwd);
  assert.ok(buffer.length >= 100, `xwd too small: ${buffer.length}`);
  const header = Array.from({ length: 25 }, (_, i) => buffer.readUInt32BE(i * 4));
  const [headerSize, version, format, depth, width, height, xoffset, byteOrder] = header;
  const [bpp, stride, visualClass, redMask, greenMask, blueMask] = header.slice(11, 17);
  const ncolors = header[19];
  assert.deepEqual([version, format, depth, xoffset, byteOrder], [7, 2, 24, 0, 0]);
  assert.deepEqual([bpp, visualClass, redMask, greenMask, blueMask], [32, 4, 0xff0000, 0xff00, 0xff]);
  const start = headerSize + 12 * ncolors;
  assert.ok(headerSize >= 100 && stride >= width * 4);
  assert.equal(buffer.length, start + height * stride);
  return { width, height, stride, start, ncolors, data: buffer };
}

export function compareXwdToPng(xwdBuffer, pngImage) {
  const xwd = decodeXwd(xwdBuffer);
  assert.deepEqual([pngImage.width, pngImage.height], [xwd.width, xwd.height]);
  let differences = 0;
  for (let y = 0; y < xwd.height; y += 1) {
    for (let x = 0; x < xwd.width; x += 1) {
      const a = xwd.start + y * xwd.stride + x * 4;
      const b = (y * xwd.width + x) * 4;
      if (
        xwd.data[a + 2] !== pngImage.data[b]
        || xwd.data[a + 1] !== pngImage.data[b + 1]
        || xwd.data[a] !== pngImage.data[b + 2]
        || pngImage.data[b + 3] !== 255
      ) {
        differences += 1;
      }
    }
  }
  return { width: xwd.width, height: xwd.height, pixels: xwd.width * xwd.height, differences };
}

export function verifyDisplayDirectory(dir, options = {}) {
  const viewports = options.viewports ?? DEFAULT_VIEWPORTS;
  const scales = options.scales ?? DEFAULT_SCALES;
  const modes = options.modes ?? ['source', 'target', 'repeat'];
  const writeReport = options.writeReport ?? true;
  const rows = [];
  for (const [width, height] of viewports) {
    for (const scale of scales) {
      for (const mode of modes) {
        const prefix = join(dir, `${width}-${scale}`, mode);
        const xwd = gunzipSync(readFileSync(`${prefix}.xwd.gz`));
        const meta = JSON.parse(readFileSync(`${prefix}.json`, 'utf8'));
        const xwdSha256 = createHash('sha256').update(xwd).digest('hex');
        assert.equal(xwdSha256, meta.x11.xwdSha256);
        const png = decodePng(readFileSync(`${prefix}.png`));
        const cmp = compareXwdToPng(xwd, png);
        assert.deepEqual([cmp.width, cmp.height], [width * scale, height * scale]);
        rows.push({
          width,
          height,
          scale,
          mode,
          xid: meta.x11.xid,
          pixels: cmp.pixels,
          differences: cmp.differences,
        });
      }
    }
  }
  const ok = rows.every((row) => row.differences === 0);
  if (writeReport) {
    writeFileSync(join(dir, 'display.json'), `${JSON.stringify({ ok, rows }, null, 2)}\n`);
  }
  return {
    ok,
    frames: rows.length,
    totalPixels: rows.reduce((sum, row) => sum + row.pixels, 0),
    differences: rows.reduce((sum, row) => sum + row.differences, 0),
    rows,
  };
}
