import assert from "node:assert/strict";
import test from "node:test";
import { crc32, deflateSync, inflateSync } from "node:zlib";
import { pngHasInk } from "./png-ink.mts";

function chunk(name: string, bytes: Buffer) {
  const out = Buffer.alloc(bytes.length + 12);
  out.writeUInt32BE(bytes.length);
  out.write(name, 4);
  bytes.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, -4)), out.length - 4);
  return out;
}

function png(type: number, pixel: (x: number) => number[]) {
  const header = Buffer.from([0, 0, 0, 48, 0, 0, 0, 48, 8, type, 0, 0, 0]);
  const row = Buffer.from([0, ...Array.from({ length: 48 }, (_, x) => pixel(x)).flat()]);
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(Buffer.concat(Array(48).fill(row)))),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

test("rejects uniform screenshots including invisible channel changes", () => {
  assert.equal(pngHasInk(png(0, () => [255])), false);
  assert.equal(pngHasInk(png(2, () => [255, 255, 255])), false);
  assert.equal(pngHasInk(png(4, (x) => [5 * x, 0])), false);
  assert.equal(pngHasInk(png(6, (x) => [x * 5, 10, 5, 0])), false);
});

test("detects visible color and opacity differences with either inflater", () => {
  assert.ok(pngHasInk(png(0, (x) => [255 * (x % 2)])));
  assert.ok(pngHasInk(png(2, (x) => [5 * x, 10, 5])));
  assert.ok(pngHasInk(png(4, (x) => [0, 5 * x])));
  let calls = 0;
  assert.ok(
    pngHasInk(
      png(6, (x) => [0, 0, 0, x < 24 ? 0 : 255]),
      (data) => {
        calls++;
        return inflateSync(data);
      },
    ),
  );
  assert.equal(calls, 1);
});
