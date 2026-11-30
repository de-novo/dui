import assert from "node:assert/strict";
import { deflateSync } from "node:zlib";
import test from "node:test";
import { TIMED_EDITS, WARMUP_EDITS } from "./pipeline.mjs";
import { decodePng, encodePng } from "./png.mjs";
import { CARD_WIDTH, matchWidth, rowHash, VIEW_WIDTH } from "./oracle.mjs";

function fill(card, width, colors) {
  const data = Buffer.alloc(VIEW_WIDTH * 4, 255);
  for (let x = 0; x < CARD_WIDTH; x++) {
    const color = x < width ? colors.interior : colors.paper;
    const offset = (card * CARD_WIDTH + x) * 4;
    data[offset] = color[0];
    data[offset + 1] = color[1];
    data[offset + 2] = color[2];
    data[offset + 3] = color[3];
  }
  return { width: VIEW_WIDTH, height: 1, data };
}

const colors = { interior: [0, 0, 0, 255], paper: [255, 255, 255, 255] };

test("timed plan is 21 warm alternating widths", () => {
  assert.equal(WARMUP_EDITS.length, 2);
  assert.equal(TIMED_EDITS.length, 21);
  assert.deepEqual(TIMED_EDITS.map((edit) => edit.screen).slice(0, 4), ["Alpha", "Beta", "Alpha", "Beta"]);
  assert.equal(TIMED_EDITS[0].width, 82);
  assert.equal(TIMED_EDITS[20].screen, "Alpha");
  assert.equal(TIMED_EDITS[20].width, 92);
  assert.equal(new Set(TIMED_EDITS.map((edit) => edit.screen)).size, 2);
});

test("png round trip", () => {
  const image = fill(0, 80, colors);
  fill(1, 80, colors).data.copy(image.data, CARD_WIDTH * 4);
  const decoded = decodePng(encodePng(image.width, image.height, image.data));
  assert.equal(decoded.width, VIEW_WIDTH);
  assert.equal(decoded.height, 1);
  assert.ok(decoded.data.equals(image.data));
});

test("png sub filter", () => {
  const width = 2;
  const height = 1;
  const raw = Buffer.from([1, 10, 0, 0, 0, 1, 0, 0, 0]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const crc = (body) => {
    let value = 0xffffffff;
    for (const byte of body) {
      value ^= byte;
      for (let bit = 0; bit < 8; bit++) value = (value >>> 1) ^ (value & 1 ? 0xedb88320 : 0);
    }
    return (value ^ 0xffffffff) >>> 0;
  };
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc(body), 8 + data.length);
    return out;
  };
  const png = Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  const decoded = decodePng(png);
  assert.deepEqual([...decoded.data.subarray(0, 4)], [10, 0, 0, 0]);
  assert.deepEqual([...decoded.data.subarray(4, 8)], [11, 0, 0, 0]);
});

test("oracle accepts the painted width and rejects the neighbour", () => {
  const image = fill(0, 82, colors);
  const beta = fill(1, 81, colors);
  beta.data.copy(image.data, CARD_WIDTH * 4, CARD_WIDTH * 4, VIEW_WIDTH * 4);
  assert.equal(matchWidth(image, 0, 82, colors).ok, true);
  assert.equal(matchWidth(image, 0, 81, colors).ok, false);
  assert.equal(matchWidth(image, 0, 83, colors).ok, false);
  assert.equal(matchWidth(image, 1, 81, colors).ok, true);
  const before = rowHash(image, 1);
  image.data[10] = 1;
  assert.equal(rowHash(image, 1), before);
  assert.equal(matchWidth(image, 0, 82, colors).ok, false);
});
