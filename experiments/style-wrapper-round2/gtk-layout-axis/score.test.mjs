import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { encodePng } from '../../renderer-geometry-visible/png.mjs';
import { compareXwdToPng, decodeXwd } from '../gtk-xwd.mjs';
import { lowerCase } from './lower.mjs';
import {
  ALL_MODES,
  expectedDiffDevicePixels,
  expectedPlacement,
  parseHexRgba,
  scoreEvidence,
} from './score.mjs';
import { verifyAxisDisplay } from './verify-display.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function renderSyntheticRgba(width, height, scale, bounds) {
  const w = width * scale;
  const h = height * scale;
  const rgba = Buffer.alloc(w * h * 4);
  const bg = parseHexRgba(authored.background).rgb;
  for (let i = 0; i < w * h; i += 1) {
    rgba[i * 4] = bg[0];
    rgba[i * 4 + 1] = bg[1];
    rgba[i * 4 + 2] = bg[2];
    rgba[i * 4 + 3] = 255;
  }
  for (const child of authored.children) {
    const [rx, ry, rw, rh] = bounds[child.id];
    const [r, g, b] = parseHexRgba(child.color).rgb;
    const x0 = Math.round(rx * scale);
    const y0 = Math.round(ry * scale);
    const x1 = Math.round((rx + rw) * scale);
    const y1 = Math.round((ry + rh) * scale);
    for (let py = y0; py < y1; py += 1) {
      for (let px = x0; px < x1; px += 1) {
        const idx = (py * w + px) * 4;
        rgba[idx] = r;
        rgba[idx + 1] = g;
        rgba[idx + 2] = b;
        rgba[idx + 3] = 255;
      }
    }
  }
  return { width: w, height: h, data: rgba };
}

function encodeSyntheticXwd(width, height, rgba) {
  const headerSize = 104;
  const stride = width * 4;
  const out = Buffer.alloc(headerSize + height * stride);
  const header = [
    headerSize, 7, 2, 24, width, height, 0, 0,
    32, 0, 32, 32, stride, 4, 0xff0000, 0xff00,
    0xff, 8, 0, 0, width, height, 0, 0, 0,
  ];
  for (let i = 0; i < 25; i += 1) out.writeUInt32BE(header[i], i * 4);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const a = headerSize + y * stride + x * 4;
      const b = (y * width + x) * 4;
      out[a] = rgba[b + 2];
      out[a + 1] = rgba[b + 1];
      out[a + 2] = rgba[b];
      out[a + 3] = 0;
    }
  }
  return out;
}

function buildSyntheticEvidence(dir, viewports = [[220, 120]], scales = [1, 2]) {
  const children = authored.children.map((child) => child.id);
  const primaryRead = {
    operation: 'Gtk.Box.orientation',
    values: { axis: 'horizontal', children, spacing: authored.spacing },
  };
  const homogeneousRead = {
    operation: 'Gtk.Box.orientation',
    values: { axis: 'horizontal', children, spacing: authored.spacing, homogeneous: true },
  };
  const lowered = lowerCase(primaryRead, homogeneousRead);

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const sub = join(dir, `${width}-${scale}`);
      mkdirSync(sub, { recursive: true });
      writeFileSync(join(sub, 'read.json'), `${JSON.stringify(primaryRead, null, 2)}\n`);
      writeFileSync(join(sub, 'read-homogeneous.json'), `${JSON.stringify(homogeneousRead, null, 2)}\n`);
      writeFileSync(join(sub, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);

      for (const mode of ALL_MODES) {
        const axis = mode === 'flipped' ? 'vertical' : 'horizontal';
        const homogeneous = mode === 'homogeneous-source' || mode === 'homogeneous-replayed';
        const placement = expectedPlacement(authored, { axis, children, spacing: authored.spacing, homogeneous });
        const img = renderSyntheticRgba(width, height, scale, placement.bounds);
        const pngBytes = encodePng(img.width, img.height, img.data);
        const pngSha = createHash('sha256').update(pngBytes).digest('hex');
        const xwdBytes = encodeSyntheticXwd(img.width, img.height, img.data);
        const xwdSha = createHash('sha256').update(xwdBytes).digest('hex');

        writeFileSync(join(sub, `${mode}.png`), pngBytes);
        writeFileSync(join(sub, `${mode}.xwd.gz`), gzipSync(xwdBytes));
        writeFileSync(
          join(sub, `${mode}.json`),
          `${JSON.stringify({
            gtk: '4.24.1',
            backend: 'x11',
            mode,
            viewport: [width, height],
            scale,
            liveBox: { axis, orientation: axis, spacing: authored.spacing, homogeneous, children },
            boxBounds: placement.boxBounds,
            bounds: placement.bounds,
            capture: {
              width: img.width,
              height: img.height,
              logicalWidth: width,
              logicalHeight: height,
              scaleFactor: scale,
              renderer: 'GskCairoRenderer',
              sha256: pngSha,
            },
            x11: { xid: '0x200001', xwdSha256: xwdSha },
          }, null, 2)}\n`,
        );
      }
    }
  }
}

test('independent expected placement and exact analytical pixel diff counts', () => {
  const children = authored.children.map((child) => child.id);
  const horiz = expectedPlacement(authored, { axis: 'horizontal', children, spacing: 10, homogeneous: false });
  const vert = expectedPlacement(authored, { axis: 'vertical', children, spacing: 10, homogeneous: false });
  const hom = expectedPlacement(authored, { axis: 'horizontal', children, spacing: 10, homogeneous: true });

  assert.deepEqual(horiz.boxBounds, [0, 0, 132, 28]);
  assert.deepEqual(horiz.bounds, {
    first: [0, 0, 24, 14],
    second: [34, 0, 56, 20],
    third: [100, 0, 32, 28],
  });

  assert.deepEqual(vert.boxBounds, [0, 0, 56, 82]);
  assert.deepEqual(vert.bounds, {
    first: [0, 0, 24, 14],
    second: [0, 24, 56, 20],
    third: [0, 54, 32, 28],
  });

  assert.deepEqual(hom.boxBounds, [0, 0, 188, 28]);
  assert.deepEqual(hom.bounds, {
    first: [0, 0, 24, 14],
    second: [66, 0, 56, 20],
    third: [132, 0, 32, 28],
  });

  assert.equal(expectedDiffDevicePixels(authored, horiz, vert, 1), 4032);
  assert.equal(expectedDiffDevicePixels(authored, horiz, vert, 2), 16128);
  assert.equal(expectedDiffDevicePixels(authored, hom, horiz, 1), 2632);
  assert.equal(expectedDiffDevicePixels(authored, hom, horiz, 2), 10528);
});

test('scoreEvidence and verifyAxisDisplay pass on valid synthetic fixtures', () => {
  const dir = mkdtempSync(join(tmpdir(), 'gtk-layout-axis-score-'));
  try {
    const viewports = [[220, 120]];
    const scales = [1, 2];
    buildSyntheticEvidence(dir, viewports, scales);

    const report = scoreEvidence(dir, { authored, viewports, scales });
    assert.equal(report.ok, true);
    assert.equal(report.limits.scoredFrames, 14);
    assert.equal(report.cases[0].comparisons.targetVsFlipped.overThreshold, 4032);
    assert.equal(report.cases[1].comparisons.targetVsFlipped.overThreshold, 16128);
    assert.equal(report.cases[0].comparisons.homogeneousSourceVsDropped.overThreshold, 2632);
    assert.equal(report.cases[1].comparisons.homogeneousSourceVsDropped.overThreshold, 10528);

    const display = verifyAxisDisplay(dir, { viewports, scales });
    assert.equal(display.ok, true);
    assert.equal(display.frames, 14);
    assert.equal(display.differences, 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('scoreEvidence rejects broken falsifier, repeat drift, wrong GTK version, and pixel shift', () => {
  const dir = mkdtempSync(join(tmpdir(), 'gtk-layout-axis-neg-'));
  try {
    const viewports = [[220, 120]];
    const scales = [1];
    buildSyntheticEvidence(dir, viewports, scales);
    const sub = join(dir, '220-1');

    // Corrupt repeat by swapping flipped pixels into repeat while updating its sha256.
    const flippedBytes = readFileSync(join(sub, 'flipped.png'));
    const repeatMeta = JSON.parse(readFileSync(join(sub, 'repeat.json'), 'utf8'));
    repeatMeta.capture.sha256 = createHash('sha256').update(flippedBytes).digest('hex');
    writeFileSync(join(sub, 'repeat.png'), flippedBytes);
    writeFileSync(join(sub, 'repeat.json'), JSON.stringify(repeatMeta));

    const drifted = scoreEvidence(dir, { authored, viewports, scales, writeReport: false });
    assert.equal(drifted.ok, false);
    assert.ok(drifted.cases[0].errors.includes('target-repeat-drift'));
    assert.ok(drifted.cases[0].errors.includes('repeat-pixel-box-mismatch'));

    // Rebuild clean, then test non-4.24.1 GTK rejection.
    buildSyntheticEvidence(dir, viewports, scales);
    const srcMeta = JSON.parse(readFileSync(join(sub, 'source.json'), 'utf8'));
    srcMeta.gtk = '4.14.5';
    writeFileSync(join(sub, 'source.json'), JSON.stringify(srcMeta));
    const wrongGtk = scoreEvidence(dir, { authored, viewports, scales, writeReport: false });
    assert.equal(wrongGtk.ok, false);
    assert.ok(wrongGtk.cases[0].errors.includes('source-gtk-version-4.14.5'));

    // Rebuild clean, then test XWD 1-pixel difference detection.
    buildSyntheticEvidence(dir, viewports, scales);
    const img = renderSyntheticRgba(220, 120, 1, expectedPlacement(authored, {
      axis: 'horizontal',
      children: ['first', 'second', 'third'],
      spacing: 10,
      homogeneous: false,
    }).bounds);
    const xwd = encodeSyntheticXwd(img.width, img.height, img.data);
    assert.equal(decodeXwd(xwd).width, 220);
    assert.equal(compareXwdToPng(xwd, img).differences, 0);
    xwd[104] ^= 0xff;
    assert.equal(compareXwdToPng(xwd, img).differences, 1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
