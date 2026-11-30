import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { decodePng, encodePng } from '../../renderer-geometry-visible/png.mjs';
import { lowerCase } from './lower.mjs';
import {
  ALL_MODES,
  modeExpectedSpec,
  parseHexRgba,
  predictFitGeometry,
  scoreEvidence,
} from './score.mjs';
import { verifyImageFitDisplay } from './verify-display.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));
const decodedAssets = Object.fromEntries(
  Object.entries(authored.assets).map(([key, spec]) => [key, decodePng(readFileSync(join(here, spec.file)))]),
);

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

function sampleBilinear(src, fx, fy) {
  const x0 = Math.max(0, Math.min(src.width - 1, Math.floor(fx)));
  const y0 = Math.max(0, Math.min(src.height - 1, Math.floor(fy)));
  const x1 = Math.max(0, Math.min(src.width - 1, x0 + 1));
  const y1 = Math.max(0, Math.min(src.height - 1, y0 + 1));
  const tx = Math.max(0, Math.min(1, fx - x0));
  const ty = Math.max(0, Math.min(1, fy - y0));
  const px = (x, y) => {
    const i = (y * src.width + x) * 4;
    return [src.data[i], src.data[i + 1], src.data[i + 2]];
  };
  const c00 = px(x0, y0);
  const c10 = px(x1, y0);
  const c01 = px(x0, y1);
  const c11 = px(x1, y1);
  return [0, 1, 2].map((ch) => Math.round(
    c00[ch] * (1 - tx) * (1 - ty)
    + c10[ch] * tx * (1 - ty)
    + c01[ch] * (1 - tx) * ty
    + c11[ch] * tx * ty,
  ));
}

function renderSyntheticPictureFrame(width, height, scale, assetKey, fit, options = {}) {
  const w = width * scale;
  const h = height * scale;
  const rgba = Buffer.alloc(w * h * 4);
  const bg = parseHexRgba(authored.presentation.background).rgb;
  const lb = parseHexRgba(authored.presentation.letterboxBackground).rgb;
  for (let i = 0; i < w * h; i += 1) {
    rgba[i * 4] = bg[0];
    rgba[i * 4 + 1] = bg[1];
    rgba[i * 4 + 2] = bg[2];
    rgba[i * 4 + 3] = 255;
  }

  const pres = authored.presentation;
  const box = {
    x: pres.stagePadding,
    y: pres.stagePadding,
    width: pres.box.width,
    height: pres.box.height,
  };
  const src = decodedAssets[assetKey];
  const geom = predictFitGeometry(fit, { width: src.width, height: src.height }, box);
  const shiftX = options.shiftXLogical ?? 0;
  const shiftY = options.shiftYLogical ?? 0;

  const bx0 = box.x * scale;
  const by0 = box.y * scale;
  const bx1 = (box.x + box.width) * scale;
  const by1 = (box.y + box.height) * scale;

  for (let py = by0; py < by1; py += 1) {
    for (let px = bx0; px < bx1; px += 1) {
      const idx = (py * w + px) * 4;
      rgba[idx] = lb[0];
      rgba[idx + 1] = lb[1];
      rgba[idx + 2] = lb[2];
      rgba[idx + 3] = 255;
    }
  }

  const [cx, cy, cw, ch] = geom.contentRectBox;
  const drawX0 = options.unclipped ? 0 : bx0;
  const drawY0 = options.unclipped ? 0 : by0;
  const drawX1 = options.unclipped ? w : bx1;
  const drawY1 = options.unclipped ? h : by1;

  for (let py = drawY0; py < drawY1; py += 1) {
    const ly = (py + 0.5) / scale - box.y - shiftY;
    if (ly < cy || ly >= cy + ch) continue;
    const fy = (ly - cy) / geom.scaleY - 0.5;
    for (let px = drawX0; px < drawX1; px += 1) {
      const lx = (px + 0.5) / scale - box.x - shiftX;
      if (lx < cx || lx >= cx + cw) continue;
      const fx = (lx - cx) / geom.scaleX - 0.5;
      const rgb = sampleBilinear(src, fx, fy);
      const idx = (py * w + px) * 4;
      rgba[idx] = rgb[0];
      rgba[idx + 1] = rgb[1];
      rgba[idx + 2] = rgb[2];
      rgba[idx + 3] = 255;
    }
  }

  return { width: w, height: h, data: rgba };
}

function writeSyntheticEvidence(root, overrides = {}, viewports = [[390, 844], [1440, 920]], scales = [1, 2]) {
  const primaryRead = {
    operation: 'Gtk.Picture.content-fit',
    values: {
      asset: authored.primary.asset,
      fit: authored.primary.fit,
      intrinsicSize: structuredClone(authored.primary.intrinsicSize),
    },
  };
  const smallRead = {
    operation: 'Gtk.Picture.content-fit',
    values: {
      asset: authored.small.asset,
      fit: authored.small.fit,
      intrinsicSize: structuredClone(authored.small.intrinsicSize),
    },
  };
  const lowered = lowerCase(primaryRead, smallRead, undefined, authored.controls);
  const pres = authored.presentation;
  const expectedBox = [pres.stagePadding, pres.stagePadding, pres.box.width, pres.box.height];

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const dir = join(root, `${width}-${scale}`);
      mkdirSync(dir, { recursive: true });
      writeFileSync(join(dir, 'read.json'), `${JSON.stringify(primaryRead, null, 2)}\n`);
      writeFileSync(join(dir, 'read-small.json'), `${JSON.stringify(smallRead, null, 2)}\n`);
      writeFileSync(join(dir, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);

      for (const mode of ALL_MODES) {
        const expected = modeExpectedSpec(mode, authored);
        const ov = overrides[mode] ?? {};
        const renderAsset = ov.assetKey ?? expected.assetKey;
        const renderFit = ov.fit ?? expected.fields.fit;
        const frame = renderSyntheticPictureFrame(width, height, scale, renderAsset, renderFit, ov);
        const png = encodePng(frame.width, frame.height, frame.data);
        const pngSha = createHash('sha256').update(png).digest('hex');
        const xwd = encodeSyntheticXwd(frame.width, frame.height, frame.data);
        const xwdSha = createHash('sha256').update(xwd).digest('hex');

        writeFileSync(join(dir, `${mode}.png`), png);
        writeFileSync(join(dir, `${mode}.xwd.gz`), gzipSync(xwd, { mtime: 0 }));
        const assetSpec = authored.assets[expected.assetKey];
        const meta = {
          gtk: '4.24.1',
          backend: 'x11',
          mode,
          viewport: [width, height],
          scale,
          extractedValues: expected.fields,
          pictureState: {
            contentFit: expected.fields.fit,
            canShrink: true,
            assetId: assetSpec.assetId,
            assetKey: expected.assetKey,
            assetBasename: `${expected.assetKey}.png`,
            assetSha256: assetSpec.sha256,
            assetBytes: readFileSync(join(here, assetSpec.file)).length,
            paintable: {
              type: 'GdkMemoryTexture',
              intrinsicWidth: assetSpec.width,
              intrinsicHeight: assetSpec.height,
              intrinsicAspectRatio: Number((assetSpec.width / assetSpec.height).toFixed(6)),
              textureWidth: assetSpec.width,
              textureHeight: assetSpec.height,
              flags: 3,
            },
          },
          frameMeasure: {
            horizontal: { min: pres.box.width, nat: pres.box.width },
            vertical: { min: pres.box.height, nat: pres.box.height },
          },
          pictureMeasure: {
            horizontal: { min: 0, nat: assetSpec.width },
            vertical: { min: 0, nat: assetSpec.height },
          },
          frameBounds: expectedBox,
          pictureBounds: expectedBox,
          capture: {
            width: frame.width,
            height: frame.height,
            logicalWidth: width,
            logicalHeight: height,
            scaleFactor: scale,
            renderer: 'GskCairoRenderer',
            sha256: pngSha,
          },
          x11: { xid: '0x200001', xwdSha256: xwdSha },
        };
        writeFileSync(join(dir, `${mode}.json`), `${JSON.stringify(meta, null, 2)}\n`);
      }
    }
  }
}

test('scoreEvidence and verifyImageFitDisplay pass on bilinear-rendered synthetic evidence across all 48 frames', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-image-fit-score-ok-'));
  try {
    writeSyntheticEvidence(root);
    const report = scoreEvidence(root);
    assert.equal(report.ok, true, JSON.stringify(report.cases.map((c) => c.errors)));
    assert.equal(report.limits.scoredFrames, 48);
    assert.equal(report.cases[0].comparisons.exactLargeContainScaleDownSha256, true);
    assert.equal(report.cases[0].comparisons.smallScaleDownVsContain.nonzero, true);

    const display = verifyImageFitDisplay(root);
    assert.equal(display.ok, true);
    assert.equal(display.frames, 48);
    assert.equal(display.differences, 0);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects wrong fit mode (fill pixels substituted into fit-cover)', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-image-fit-wrong-cover-'));
  try {
    writeSyntheticEvidence(root, { 'fit-cover': { fit: 'fill' } }, [[390, 844]], [1]);
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('fit-cover:cropped-landmark-still-visible:edgeLeft'));
    assert.ok(errs.includes('fit-cover:cropped-landmark-still-visible:edgeRight'));
    assert.ok(errs.includes('fit-cover:center-aspect-ratio-mismatch'));
    assert.ok(errs.includes('control-did-not-discriminate:fit-cover-vs-fit-fill'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects cover pixels substituted into fit-fill (missing cropped edges & wrong center stretch)', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-image-fit-wrong-fill-'));
  try {
    writeSyntheticEvidence(root, { 'fit-fill': { fit: 'cover' } }, [[390, 844]], [1]);
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('fit-fill:landmark-interior-mismatch:edgeLeft'));
    assert.ok(errs.includes('fit-fill:landmark-interior-mismatch:edgeRight'));
    assert.ok(errs.includes('fit-fill:center-aspect-ratio-mismatch'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects contain substituted into small-target scale-down', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-image-fit-wrong-scaledown-'));
  try {
    writeSyntheticEvidence(root, { 'small-target': { fit: 'contain' } }, [[390, 844]], [1]);
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('small-target:occupied-content-bounds-mismatch'));
    assert.ok(errs.includes('small-target:letterbox-region-impurity'));
    assert.ok(errs.includes('control-did-not-discriminate:small-scale-down-vs-contain'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects unclipped cover spillover into stage margin', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-image-fit-spillover-'));
  try {
    writeSyntheticEvidence(root, { 'fit-cover': { unclipped: true } }, [[390, 844]], [1]);
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('fit-cover:stage-margin-spillover'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects off-center placement and unswapped asset', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-image-fit-shift-'));
  try {
    writeSyntheticEvidence(
      root,
      {
        'small-target': { shiftXLogical: 8 },
        'asset-swapped': { assetKey: 'wide-large' },
      },
      [[390, 844]],
      [1],
    );
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('small-target:center-not-centered-in-box'));
    assert.ok(errs.includes('small-target:occupied-content-bounds-mismatch'));
    assert.ok(errs.includes('control-did-not-discriminate:target-vs-asset-swapped'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
