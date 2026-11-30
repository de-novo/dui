import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';

const dir = process.argv[2];
const rows = [];
for (const [width, height] of [[390, 844], [1440, 920]]) {
  for (const scale of [1, 2]) {
    for (const mode of ['source', 'target', 'repeat', 'moved']) {
      const prefix = join(dir, width + '-' + scale, mode);
      const xwd = gunzipSync(readFileSync(prefix + '.xwd.gz'));
      const meta = JSON.parse(readFileSync(prefix + '.json', 'utf8'));
      assert.equal(createHash('sha256').update(xwd).digest('hex'), meta.x11.xwdSha256);
      // XWDFileHeader is 25 big-endian CARD32 values, followed by a name and 12-byte XWDColors.
      const header = Array.from({ length: 25 }, (_, i) => xwd.readUInt32BE(i * 4));
      const [headerSize, version, format, depth, w, h, xoffset, byteOrder] = header;
      const [bpp, stride, visualClass, red, green, blue] = header.slice(11, 17);
      assert.deepEqual([version, format, depth, w, h, xoffset, byteOrder], [7, 2, 24, width * scale, height * scale, 0, 0]);
      assert.deepEqual([bpp, visualClass, red, green, blue], [32, 4, 0xff0000, 0xff00, 0xff]);
      const start = headerSize + 12 * header[19];
      assert.ok(headerSize >= 100 && stride >= w * 4);
      assert.equal(xwd.length, start + h * stride);
      const png = decodePng(readFileSync(prefix + '.png'));
      assert.deepEqual([png.width, png.height], [w, h]);
      let differences = 0;
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const a = start + y * stride + x * 4;
          const b = (y * w + x) * 4;
          if (xwd[a + 2] !== png.data[b] || xwd[a + 1] !== png.data[b + 1] ||
              xwd[a] !== png.data[b + 2] || png.data[b + 3] !== 255) differences++;
        }
      }
      rows.push({ width, height, scale, mode, xid: meta.x11.xid, pixels: w * h, differences });
    }
  }
}
const ok = rows.every(row => row.differences === 0);
writeFileSync(join(dir, 'display.json'), JSON.stringify({ ok, rows }, null, 2) + '\n');
console.log(JSON.stringify({ ok, frames: rows.length, differences: rows.reduce((n, row) => n + row.differences, 0) }));
if (!ok) process.exitCode = 1;
