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
  modeExpectedConfig,
  parseHexRgba,
  scoreEvidence,
} from './score.mjs';
import { verifyOverlayDisplay } from './verify-display.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function renderSyntheticRgba(width, height, scale, placement) {
  const specs = Object.fromEntries(authored.children.map((child) => [child.id, child]));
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
  for (const id of placement.children) {
    const [rx, ry, rw, rh] = placement.bounds[id];
    const [r, g, b] = parseHexRgba(specs[id].color).rgb;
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

function buildSyntheticEvidence(dir, viewports = [[240, 140]], scales = [1, 2]) {
  const primaryRead = {
    operation: 'Gtk.Overlay',
    values: {
      children: authored.primary.children,
      alignment: authored.primary.alignment,
      offsets: authored.primary.offsets,
      childClip: authored.primary.childClip,
    },
  };
  const mfRead = {
    operation: 'Gtk.Overlay',
    values: {
      children: authored.measureControl.children,
      alignment: authored.measureControl.alignment,
      offsets: authored.measureControl.offsets,
      childClip: authored.measureControl.childClip,
    },
  };
  const mtRead = {
    operation: 'Gtk.Overlay',
    values: {
      children: authored.measureControl.children,
      alignment: authored.measureControl.alignment,
      offsets: authored.measureControl.offsets,
      childClip: authored.measureControl.childClip,
      measureOverlay: authored.measureControl.measureTrue,
    },
  };
  const lowered = lowerCase(primaryRead, mfRead, mtRead);

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const sub = join(dir, `${width}-${scale}`);
      mkdirSync(sub, { recursive: true });
      writeFileSync(join(sub, 'read.json'), `${JSON.stringify(primaryRead, null, 2)}\n`);
      writeFileSync(join(sub, 'read-measure-false.json'), `${JSON.stringify(mfRead, null, 2)}\n`);
      writeFileSync(join(sub, 'read-measure-true.json'), `${JSON.stringify(mtRead, null, 2)}\n`);
      writeFileSync(join(sub, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);

      for (const mode of ALL_MODES) {
        const cfg = modeExpectedConfig(authored, mode);
        const placement = expectedPlacement(authored, cfg);
        const img = renderSyntheticRgba(width, height, scale, placement);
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
            liveOverlay: {
              mainChild: cfg.children[0],
              overlayChildren: cfg.children.slice(1),
              children: cfg.children,
              alignment: cfg.alignment,
              offsets: cfg.offsets,
              childClip: cfg.childClip,
              overflow: 'visible',
              measureOverlay: cfg.measureOverlay,
              clipOverlay: [],
            },
            overlayMeasure: placement.overlayMeasure,
            overlayBounds: placement.overlayBounds,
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

test('independent expected placement, occlusion, and analytical pixel diff counts', () => {
  const primary = expectedPlacement(authored, modeExpectedConfig(authored, 'target'));
  const reordered = expectedPlacement(authored, modeExpectedConfig(authored, 'reordered'));
  const shifted = expectedPlacement(authored, modeExpectedConfig(authored, 'shifted'));
  const measureFalse = expectedPlacement(authored, modeExpectedConfig(authored, 'measure-false-source'));
  const measureTrue = expectedPlacement(authored, modeExpectedConfig(authored, 'measure-true-source'));

  assert.deepEqual(primary.overlayMeasure, { horizontal: { min: 120, nat: 120 }, vertical: { min: 80, nat: 80 } });
  assert.deepEqual(primary.overlayBounds, [0, 0, 120, 80]);
  assert.deepEqual(primary.bounds, {
    base: [0, 0, 120, 80],
    mid: [18, 14, 64, 44],
    front: [46, 28, 52, 36],
  });
  assert.deepEqual(primary.overlaps, [{ bottom: 'mid', top: 'front', rect: [46, 28, 36, 30], logicalPixels: 1080 }]);

  assert.deepEqual(reordered.bounds, primary.bounds);
  assert.deepEqual(reordered.overlaps, [{ bottom: 'front', top: 'mid', rect: [46, 28, 36, 30], logicalPixels: 1080 }]);

  assert.deepEqual(shifted.bounds.front, [62, 8, 52, 36]);
  assert.deepEqual(shifted.overlaps, [{ bottom: 'mid', top: 'front', rect: [62, 14, 20, 30], logicalPixels: 600 }]);

  assert.deepEqual(measureFalse.overlayMeasure, { horizontal: { min: 120, nat: 120 }, vertical: { min: 80, nat: 80 } });
  assert.deepEqual(measureFalse.overlayBounds, [0, 0, 120, 80]);
  assert.deepEqual(measureFalse.bounds, {
    base: [0, 0, 120, 80],
    wide: [0, 68, 180, 36],
    anchor: [86, 54, 28, 20],
  });

  assert.deepEqual(measureTrue.overlayMeasure, { horizontal: { min: 180, nat: 180 }, vertical: { min: 104, nat: 104 } });
  assert.deepEqual(measureTrue.overlayBounds, [0, 0, 180, 104]);
  assert.deepEqual(measureTrue.bounds, {
    base: [0, 0, 180, 104],
    wide: [0, 68, 180, 36],
    anchor: [146, 78, 28, 20],
  });

  assert.equal(expectedDiffDevicePixels(authored, primary, reordered, 1), 1080);
  assert.equal(expectedDiffDevicePixels(authored, primary, reordered, 2), 4320);
  assert.equal(expectedDiffDevicePixels(authored, primary, shifted, 1), 2592);
  assert.equal(expectedDiffDevicePixels(authored, primary, shifted, 2), 10368);
  assert.equal(expectedDiffDevicePixels(authored, measureTrue, measureFalse, 1), 5200);
  assert.equal(expectedDiffDevicePixels(authored, measureTrue, measureFalse, 2), 20800);
});

test('scoreEvidence and verifyOverlayDisplay pass on valid synthetic fixtures', () => {
  const dir = mkdtempSync(join(tmpdir(), 'gtk-layout-overlay-score-'));
  try {
    const viewports = [[240, 140]];
    const scales = [1, 2];
    buildSyntheticEvidence(dir, viewports, scales);

    const report = scoreEvidence(dir, { authored, viewports, scales });
    assert.equal(report.ok, true);
    assert.equal(report.limits.scoredFrames, 18);
    assert.equal(report.cases[0].comparisons.targetVsReordered.overThreshold, 1080);
    assert.equal(report.cases[1].comparisons.targetVsReordered.overThreshold, 4320);
    assert.equal(report.cases[0].comparisons.targetVsShifted.overThreshold, 2592);
    assert.equal(report.cases[1].comparisons.targetVsShifted.overThreshold, 10368);
    assert.equal(report.cases[0].comparisons.measureTrueVsFalse.overThreshold, 5200);
    assert.equal(report.cases[1].comparisons.measureTrueVsFalse.overThreshold, 20800);

    const display = verifyOverlayDisplay(dir, { viewports, scales });
    assert.equal(display.ok, true);
    assert.equal(display.frames, 18);
    assert.equal(display.differences, 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('scoreEvidence rejects inverted occlusion, repeat drift, wrong GTK version, and XWD mismatch', () => {
  const dir = mkdtempSync(join(tmpdir(), 'gtk-layout-overlay-neg-'));
  try {
    const viewports = [[240, 140]];
    const scales = [1];
    buildSyntheticEvidence(dir, viewports, scales);
    const sub = join(dir, '240-1');

    // Swap target pixels into reordered while keeping reordered metadata (occlusion fails).
    const targetBytes = readFileSync(join(sub, 'target.png'));
    const reorderedMeta = JSON.parse(readFileSync(join(sub, 'reordered.json'), 'utf8'));
    reorderedMeta.capture.sha256 = createHash('sha256').update(targetBytes).digest('hex');
    writeFileSync(join(sub, 'reordered.png'), targetBytes);
    writeFileSync(join(sub, 'reordered.json'), JSON.stringify(reorderedMeta));

    const badOrder = scoreEvidence(dir, { authored, viewports, scales, writeReport: false });
    assert.equal(badOrder.ok, false);
    assert.ok(badOrder.cases[0].errors.includes('reordered-occlusion-mismatch'));
    assert.ok(badOrder.cases[0].errors.includes('reordered-occlusion-control-mismatch'));

    // Rebuild clean, then test wrong GTK version.
    buildSyntheticEvidence(dir, viewports, scales);
    const srcMeta = JSON.parse(readFileSync(join(sub, 'source.json'), 'utf8'));
    srcMeta.gtk = '4.14.5';
    writeFileSync(join(sub, 'source.json'), JSON.stringify(srcMeta));
    const wrongGtk = scoreEvidence(dir, { authored, viewports, scales, writeReport: false });
    assert.equal(wrongGtk.ok, false);
    assert.ok(wrongGtk.cases[0].errors.includes('source-gtk-version-4.14.5'));

    // Rebuild clean, then test XWD 1-pixel mismatch.
    buildSyntheticEvidence(dir, viewports, scales);
    const placement = expectedPlacement(authored, modeExpectedConfig(authored, 'target'));
    const img = renderSyntheticRgba(240, 140, 1, placement);
    const xwd = encodeSyntheticXwd(img.width, img.height, img.data);
    assert.equal(decodeXwd(xwd).width, 240);
    assert.equal(compareXwdToPng(xwd, img).differences, 0);
    xwd[104] ^= 0xff;
    assert.equal(compareXwdToPng(xwd, img).differences, 1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
