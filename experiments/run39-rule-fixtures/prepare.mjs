// Write the TSX project, Chrome oracles, and the two-tone mark from fixtures.mjs.
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { deflateSync, crc32 } from "node:zlib";
import { fileURLToPath } from "node:url";
import { page, rows, tsx } from "./fixtures.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const pkg = join(root, "source/pkg");
const src = join(pkg, "src");
const oracle = join(root, "source/oracle");
mkdirSync(src, { recursive: true });
mkdirSync(oracle, { recursive: true });

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type), data]);
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const sum = Buffer.alloc(4);
  sum.writeUInt32BE(crc32(body) >>> 0);
  return Buffer.concat([len, body, sum]);
}
function mark() {
  const w = 32, h = 24;
  const raw = Buffer.alloc((1 + w * 3) * h);
  for (let y = 0; y < h; y++) {
    const row = y * (1 + w * 3);
    raw[row] = 0;
    for (let x = 0; x < w; x++) {
      const i = row + 1 + x * 3;
      const left = x < 16;
      raw[i] = left ? 0x16 : 0x92;
      raw[i + 1] = left ? 0x74 : 0x1c;
      raw[i + 2] = left ? 0x5c : 0x36;
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  const png = Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  const file = join(oracle, "mark.png");
  writeFileSync(file, png);
  writeFileSync(join(src, "mark.png"), png);
  return createHash("sha256").update(png).digest("hex");
}

const digest = mark();
for (const row of rows) {
  writeFileSync(join(src, row.file + ".tsx"), tsx(row));
  if (row.css) writeFileSync(join(src, row.file + ".css"), row.css + "\n");
  writeFileSync(join(oracle, row.file + ".html"), page(row, false));
  writeFileSync(join(oracle, row.file + ".negative.html"), page(row, true));
}
writeFileSync(join(root, "source/manifest.json"), JSON.stringify({
  rows: rows.map((row) => ({ id: row.id, file: row.file, fn: row.fn, align: !!row.align })),
  mark: { width: 32, height: 24, sha256: digest },
}, null, 2));
console.log("prepared", rows.length, "mark", digest);
