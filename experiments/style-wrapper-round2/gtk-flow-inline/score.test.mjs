import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { decodePng, encodePng } from '../../renderer-geometry-visible/png.mjs';
import { lowerExtracted } from './lower.mjs';
import {
  diffFrames,
  measureAnchorInk,
  measureInlineTextInk,
  parseHexColor,
  scoreEvidence,
} from './score.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function fillRect(rgba, width, height, x0, y0, x1, y1, rgb) {
  for (let y = Math.max(0, y0); y < Math.min(height, y1); y += 1) {
    for (let x = Math.max(0, x0); x < Math.min(width, x1); x += 1) {
      const index = (y * width + x) * 4;
      rgba[index] = rgb[0];
      rgba[index + 1] = rgb[1];
      rgba[index + 2] = rgb[2];
      rgba[index + 3] = 255;
    }
  }
}

function syntheticInlineFrame(logicalW, logicalH, scale, mode) {
  const width = logicalW * scale;
  const height = logicalH * scale;
  const rgba = Buffer.alloc(width * height * 4);
  rgba.fill(255);
  const black = [0, 0, 0];
  const red = parseHexColor(authored.widget.color);

  // Synthetic test image only (not a GTK capture): paints left text block, red chip, right text block.
  const chipW = authored.widget.width;
  const chipH = authored.widget.height;
  let bounds;
  if (mode === 'moved') {
    fillRect(rgba, width, height, 2 * scale, 4 * scale, 22 * scale, 14 * scale, black);
    fillRect(rgba, width, height, 28 * scale, 4 * scale, 56 * scale, 14 * scale, black);
    bounds = [60, 4, chipW, chipH];
    fillRect(rgba, width, height, bounds[0] * scale, bounds[1] * scale, (bounds[0] + chipW) * scale, (bounds[1] + chipH) * scale, red);
  } else {
    fillRect(rgba, width, height, 2 * scale, 4 * scale, 22 * scale, 14 * scale, black);
    bounds = [26, 4, chipW, chipH];
    fillRect(rgba, width, height, bounds[0] * scale, bounds[1] * scale, (bounds[0] + chipW) * scale, (bounds[1] + chipH) * scale, red);
    fillRect(rgba, width, height, 54 * scale, 4 * scale, 82 * scale, 14 * scale, black);
  }
  const png = encodePng(width, height, rgba);
  const sha256 = createHash('sha256').update(png).digest('hex');
  return { png, sha256, width, height, bounds, anchorOffset: mode === 'moved' ? 12 : 5 };
}

function writeSyntheticFixture(rootDir, viewports, scales, mutate) {
  const lowered = lowerExtracted({
    operation: 'Gtk.TextView.anchor',
    values: {
      direction: authored.direction,
      runs: authored.insertions.map((entry) => (
        entry.type === 'text'
          ? { kind: 'text', text: entry.text }
          : { kind: 'anchor', widget: entry.widgetId }
      )),
    },
  });
  for (const [w, h] of viewports) {
    for (const s of scales) {
      const dir = join(rootDir, `${w}-${s}`);
      mkdirSync(dir, { recursive: true });
      const planCopy = structuredClone(lowered);
      mutate?.('lowered', { w, h, s, lowered: planCopy });
      writeFileSync(join(dir, 'lowered.json'), `${JSON.stringify(planCopy, null, 2)}\n`);
      for (const mode of ['source', 'target', 'repeat', 'moved']) {
        const frame = syntheticInlineFrame(w, h, s, mode);
        const meta = {
          gtk: '4.24.1',
          mode,
          direction: 'ltr',
          anchorWidget: 'chip',
          anchorOffset: frame.anchorOffset,
          bounds: { chip: frame.bounds },
          capture: {
            width: frame.width,
            height: frame.height,
            logicalWidth: w,
            logicalHeight: h,
            scaleFactor: s,
            renderer: 'SyntheticTest',
            sha256: frame.sha256,
          },
        };
        const record = { png: frame.png, meta };
        mutate?.(mode, { w, h, s, record, syntheticInlineFrame });
        writeFileSync(join(dir, `${mode}.png`), record.png);
        writeFileSync(join(dir, `${mode}.json`), `${JSON.stringify(record.meta, null, 2)}\n`);
      }
    }
  }
}

test('diffFrames, measureAnchorInk, and measureInlineTextInk detect placement and shift', () => {
  const targetFrame = syntheticInlineFrame(120, 32, 1, 'target');
  const movedFrame = syntheticInlineFrame(120, 32, 1, 'moved');
  const targetImg = decodePng(targetFrame.png);
  const movedImg = decodePng(movedFrame.png);

  const same = diffFrames(targetImg, targetImg);
  assert.equal(same.ok, true);
  assert.equal(same.overThreshold, 0);
  assert.equal(same.nonzero, false);

  const transparent = { ...targetImg, data: Buffer.from(targetImg.data) };
  transparent.data[3] = 0;
  assert.equal(diffFrames(targetImg, transparent).overThreshold, 1);

  const shifted = diffFrames(targetImg, movedImg);
  assert.equal(shifted.ok, true);
  assert.equal(shifted.nonzero, true);
  assert.ok(shifted.overThreshold > 0);
  assert.ok(shifted.box.x >= 26);

  const red = parseHexColor(authored.widget.color);
  const white = parseHexColor(authored.background);
  const targetAnchor = measureAnchorInk(targetImg, targetFrame.bounds, 1, red);
  assert.equal(targetAnchor.agrees, true);
  assert.equal(targetAnchor.inside, 24 * 12);
  assert.equal(targetAnchor.outsideMatch, 0);

  const targetText = measureInlineTextInk(targetImg, targetFrame.bounds, 1, white, red);
  assert.ok(targetText.leftInk > 0);
  assert.ok(targetText.rightInk > 0);

  const movedText = measureInlineTextInk(movedImg, movedFrame.bounds, 1, white, red);
  assert.ok(movedText.leftInk > 0);
  assert.equal(movedText.rightInk, 0);
});

test('scoreEvidence passes on valid synthetic 4-case fixture and fails on broken controls', () => {
  const viewports = [[120, 32], [160, 40]];
  const scales = [1, 2];

  const goodDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-good-'));
  try {
    writeSyntheticFixture(goodDir, viewports, scales);
    const report = scoreEvidence(goodDir, { authored, viewports, scales });
    assert.equal(report.ok, true, JSON.stringify(report.cases));
    assert.equal(report.cases.length, 4);
    for (const entry of report.cases) {
      assert.equal(entry.ok, true);
      assert.equal(entry.comparisons.exactSourceTargetSha256, true);
      assert.equal(entry.comparisons.exactTargetRepeatSha256, true);
      assert.equal(entry.comparisons.targetVsMoved.nonzero, true);
      assert.equal(entry.comparisons.anchorShiftLogicalX, 34);
    }
  } finally {
    rmSync(goodDir, { recursive: true, force: true });
  }

  // Falsifier regression: moved plan matches control plan -> rejected.
  const samePlanDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-sameplan-'));
  try {
    writeSyntheticFixture(samePlanDir, [[120, 32]], [1], (kind, ctx) => {
      if (kind === 'lowered') ctx.lowered.moved.fields.runs = structuredClone(ctx.lowered.repeat.fields.runs);
    });
    const report = scoreEvidence(samePlanDir, { authored, viewports: [[120, 32]], scales: [1] });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('moved-plan-identical-to-control'));
  } finally {
    rmSync(samePlanDir, { recursive: true, force: true });
  }

  // Falsifier regression: moved pixels identical to target -> rejected.
  const samePixelsDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-samepx-'));
  try {
    writeSyntheticFixture(samePixelsDir, [[120, 32]], [1], (kind, ctx) => {
      if (kind === 'moved') {
        const copy = ctx.syntheticInlineFrame(ctx.w, ctx.h, ctx.s, 'target');
        ctx.record.png = copy.png;
        ctx.record.meta.bounds.chip = copy.bounds;
        ctx.record.meta.anchorOffset = copy.anchorOffset;
        ctx.record.meta.capture.sha256 = copy.sha256;
      }
    });
    const report = scoreEvidence(samePixelsDir, { authored, viewports: [[120, 32]], scales: [1] });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('moved-falsifier-zero-diff'));
    assert.ok(report.cases[0].errors.includes('moved-anchor-x-not-shifted'));
  } finally {
    rmSync(samePixelsDir, { recursive: true, force: true });
  }

  // Repeat control regression: drifted repeat frame -> rejected.
  const driftedRepeatDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-repeat-'));
  try {
    writeSyntheticFixture(driftedRepeatDir, [[120, 32]], [1], (kind, ctx) => {
      if (kind === 'repeat') {
        const decoded = decodePng(ctx.record.png);
        decoded.data[0] = 0;
        const mutated = encodePng(decoded.width, decoded.height, decoded.data);
        ctx.record.png = mutated;
        ctx.record.meta.capture.sha256 = createHash('sha256').update(mutated).digest('hex');
      }
    });
    const report = scoreEvidence(driftedRepeatDir, { authored, viewports: [[120, 32]], scales: [1] });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('repeat-instability'));
  } finally {
    rmSync(driftedRepeatDir, { recursive: true, force: true });
  }

  // Version gate regression: non-4.24.1 GTK version -> rejected.
  const wrongVersionDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-ver-'));
  try {
    writeSyntheticFixture(wrongVersionDir, [[120, 32]], [1], (kind, ctx) => {
      if (kind === 'source') ctx.record.meta.gtk = '4.14.5';
    });
    const report = scoreEvidence(wrongVersionDir, { authored, viewports: [[120, 32]], scales: [1] });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('source-gtk-version-4.14.5'));
  } finally {
    rmSync(wrongVersionDir, { recursive: true, force: true });
  }

  // Missing anchor ink and SHA-256 mismatch -> rejected.
  const badInkDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-ink-'));
  try {
    writeSyntheticFixture(badInkDir, [[120, 32]], [1], (kind, ctx) => {
      if (kind === 'target') {
        const decoded = decodePng(ctx.record.png);
        fillRect(decoded.data, decoded.width, decoded.height, 26, 4, 50, 16, [255, 255, 255]);
        ctx.record.png = encodePng(decoded.width, decoded.height, decoded.data);
      }
    });
    const report = scoreEvidence(badInkDir, { authored, viewports: [[120, 32]], scales: [1] });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('target-sha256-mismatch'));
    assert.ok(report.cases[0].errors.includes('target-anchor-ink'));
    assert.ok(report.cases[0].errors.includes('source-target-pixel-diff'));
  } finally {
    rmSync(badInkDir, { recursive: true, force: true });
  }
});
