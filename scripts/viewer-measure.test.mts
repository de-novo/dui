import assert from "node:assert/strict";
import test from "node:test";
import { crc32, deflateSync } from "node:zlib";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { compare, similarity } from "./viewer-measure.mts";

function image(w: number, h: number, low = 0, high = 255) {
  const data = new Uint8Array(w * h * 4);
  for (let i = 0; i < w * h; i++) {
    data.fill(i % w < w / 2 ? low : high, i * 4, i * 4 + 3);
    data[i * 4 + 3] = 255;
  }
  return { width: w, height: h, data };
}
function chunk(kind: string, payload: Buffer) {
  const out = Buffer.alloc(12 + payload.length);
  out.writeUInt32BE(payload.length);
  out.write(kind, 4);
  payload.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, -4)), out.length - 4);
  return out;
}
function png(w: number, h: number, cut = 0) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(w);
  header.writeUInt32BE(h, 4);
  header[8] = 8;
  header[9] = 6;
  const row = Buffer.concat([Buffer.from([0]), image(w, 1).data]);
  const raw = Buffer.concat(Array(h).fill(row));
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw.subarray(0, raw.length - cut))),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
test("SSIM checks every valid window and rejects uniform, misaligned or transparent images", () => {
  const a = image(31, 32);
  assert.ok(Math.abs(similarity(a, a) - 1) < 1e-12);
  const b = image(31, 32, 255, 0);
  const score = similarity(a, b);
  assert.ok(score >= 0 && score < 0.95);
  assert.equal(score, similarity(b, a));
  const last = image(31, 32);
  last.data[last.data.length - 2] = 0;
  assert.ok(similarity(a, last) < 1);
  assert.throws(() => similarity(a, image(32, 31)), /Misaligned/);
  assert.throws(() => similarity(a, image(31, 32, 1, 1)), /Uniform/);
  b.data[3] = 20;
  assert.throws(() => similarity(a, b), /opaque/);
});
test("one-window result matches analytic constant-offset luminance", () => {
  const a = image(11, 11, 10, 60),
    b = image(11, 11, 50, 100);
  const weight = (i: number) => Math.exp(-((i - 5) ** 2) / 4.5);
  const total = Array.from({ length: 11 }, (_, i) => weight(i)).reduce((x, y) => x + y);
  const mean = 10 + 25 * (1 - 1 / total);
  const expected =
    (2 * mean * (mean + 40) + 2.55 ** 2) / (mean ** 2 + (mean + 40) ** 2 + 2.55 ** 2);
  assert.ok(Math.abs(similarity(a, b) - expected) < 1e-12);
});
test("pair evidence binds exact pixels and replay, leaving unproved probes empty", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "dui-pairs-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const evidenceKey = "e".repeat(64),
    campaign = "a".repeat(64);
  const assessment = {
    version: 1,
    campaign,
    cases: [
      {
        evidenceKey,
        width: 390,
        height: 844,
        probes: ["title", "absent", "ambiguous", "zero", "outside", "above"],
      },
    ],
  };
  function file(image: string, bytes: Buffer) {
    writeFileSync(join(dir, image), bytes);
    return { image, sha256: createHash("sha256").update(bytes).digest("hex") };
  }
  const box = { id: "title", x: -5, y: 2, width: 80, height: 20 };
  const duplicate = { ...box, id: "ambiguous" },
    zero = { ...box, id: "zero" };
  const outside = { ...box, id: "outside", x: 390 },
    above = { ...box, id: "above", y: -20 };
  const reference = {
    ...file("ref.png", png(390, 844)),
    boxes: [box, duplicate, zero, outside, above],
  };
  const viewer = {
    ...file("model.png", png(390, 844)),
    boxes: [
      { ...box, x: -4, height: 25 },
      duplicate,
      duplicate,
      { ...zero, width: 0 },
      outside,
      above,
    ],
  };
  const pair = { evidenceKey, reference, viewer };
  const input = { version: 1, campaign, cases: [pair] };
  const run = () => compare(assessment, input, dir);
  assert.throws(
    () => compare(assessment, { ...input, cases: [{ ...pair, viewer: reference }] }, dir),
    /separate image/,
  );
  const [sample] = run().cases;
  assert.deepEqual(sample.geometryErrorsPx, [5, null, null, null, null, null]);
  assert.ok(Math.abs(sample.ssim - 1) < 1e-12);
  assert.equal("rendered" in sample, false);
  assert.equal("localeMatched" in sample, false);
  assert.throws(() => compare(assessment, { ...input, campaign: evidenceKey }, dir), /Campaign/);
  assert.throws(
    () => compare(assessment, { ...input, cases: [{ ...pair, evidenceKey: campaign }] }, dir),
    /Unknown/,
  );
  assert.throws(() => compare(assessment, { ...input, cases: [pair, pair] }, dir), /duplicate/);
  writeFileSync(join(dir, viewer.image), "changed");
  assert.throws(run, /Changed/);
  Object.assign(viewer, file("wrong.png", png(390, 843)));
  assert.throws(run, /viewport/);
  Object.assign(viewer, file("short.png", png(390, 844, 1)));
  assert.throws(run, /incomplete PNG/);
  const damaged = png(390, 844);
  damaged[40] ^= 1;
  Object.assign(viewer, file("broken.png", damaged));
  assert.throws(run, /Corrupt PNG/);
});
