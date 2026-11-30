import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';
import { encodePng } from '../../renderer-geometry-visible/png.mjs';
import {
  canonical,
  lowerDirectory,
  lowerExtracted,
} from '../gtk-flow-inline/lower.mjs';
import {
  measureAnchorInk,
  measureInlineTextInk,
  normalizeRect,
  parseHexColor,
  scoreEvidence,
} from '../gtk-flow-inline/score.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function sampleRtlExtraction() {
  return {
    operation: 'Gtk.TextView.anchor',
    values: {
      runs: authored.insertions.map((entry) => (
        entry.type === 'text'
          ? { kind: 'text', text: entry.text }
          : { kind: 'anchor', widget: entry.widgetId }
      )),
      direction: authored.direction,
    },
  };
}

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

function syntheticRtlFrame(logicalW, logicalH, scale, mode) {
  const width = logicalW * scale;
  const height = logicalH * scale;
  const rgba = Buffer.alloc(width * height * 4);
  rgba.fill(255);
  const black = [0, 0, 0];
  const red = parseHexColor(authored.widget.color);
  const chipW = authored.widget.width;
  const chipH = authored.widget.height;

  // Synthetic RTL visual placement right-aligned inside logicalW:
  // Control (source/target/repeat): [Arabic (left)] [chip (mid)] [Hebrew (right)]
  // Moved (anchor at logical end):  [chip (leftmost)] [Arabic (mid)] [Hebrew (right)]
  const rightEdge = logicalW - 4;
  const hebrewW = 34;
  const arabicW = 54;
  const spaceW = 5;

  const hebrewX = rightEdge - hebrewW;
  let bounds;
  let arabicX;
  let liveRuns;
  let bufferText;
  let anchorOffset;
  let runVisualBounds;
  let measuredVisualOrder;

  if (mode === 'moved') {
    arabicX = hebrewX - 2 * spaceW - arabicW;
    const chipX = arabicX - spaceW - chipW;
    bounds = [chipX, 3, chipW, chipH];
    fillRect(rgba, width, height, chipX * scale, 3 * scale, (chipX + chipW) * scale, (3 + chipH) * scale, red);
    fillRect(rgba, width, height, arabicX * scale, 3 * scale, (arabicX + arabicW) * scale, 15 * scale, black);
    fillRect(rgba, width, height, hebrewX * scale, 3 * scale, (hebrewX + hebrewW) * scale, 15 * scale, black);

    liveRuns = [
      { kind: 'text', text: `${authored.insertions[0].text}${authored.insertions[2].text}` },
      { kind: 'anchor', widget: 'chip' },
    ];
    bufferText = `${authored.insertions[0].text}${authored.insertions[2].text}\ufffc`;
    anchorOffset = authored.insertions[0].text.length + authored.insertions[2].text.length;
    runVisualBounds = [
      {
        runIndex: 0,
        kind: 'text',
        text: `${authored.insertions[0].text}${authored.insertions[2].text}`,
        startOffset: 0,
        endOffset: 13,
        charCount: 14,
        strongCharCount: 11,
        strongBidiClasses: ['AL', 'R'],
        allRect: [arabicX - spaceW, 0, (hebrewX + hebrewW) - (arabicX - spaceW), 19],
        strongRect: [arabicX, 0, (hebrewX + hebrewW) - arabicX, 19],
        intraRunOrder: 'rtl',
      },
      {
        runIndex: 1,
        kind: 'anchor',
        widget: 'chip',
        startOffset: anchorOffset,
        endOffset: anchorOffset,
        charCount: 1,
        allRect: bounds,
        strongRect: bounds,
        widgetBounds: bounds,
      },
    ];
    measuredVisualOrder = [
      { runIndex: 1, kind: 'anchor', label: 'chip', xMin: chipX, xMax: chipX + chipW },
      {
        runIndex: 0,
        kind: 'text',
        label: `${authored.insertions[0].text}${authored.insertions[2].text}`,
        xMin: arabicX,
        xMax: hebrewX + hebrewW,
      },
    ];
  } else {
    const chipX = hebrewX - spaceW - chipW;
    arabicX = chipX - spaceW - arabicW;
    bounds = [chipX, 3, chipW, chipH];
    fillRect(rgba, width, height, arabicX * scale, 3 * scale, (arabicX + arabicW) * scale, 15 * scale, black);
    fillRect(rgba, width, height, chipX * scale, 3 * scale, (chipX + chipW) * scale, (3 + chipH) * scale, red);
    fillRect(rgba, width, height, hebrewX * scale, 3 * scale, (hebrewX + hebrewW) * scale, 15 * scale, black);

    liveRuns = [
      { kind: 'text', text: authored.insertions[0].text },
      { kind: 'anchor', widget: 'chip' },
      { kind: 'text', text: authored.insertions[2].text },
    ];
    bufferText = `${authored.insertions[0].text}\ufffc${authored.insertions[2].text}`;
    anchorOffset = authored.insertions[0].text.length;
    runVisualBounds = [
      {
        runIndex: 0,
        kind: 'text',
        text: authored.insertions[0].text,
        startOffset: 0,
        endOffset: 4,
        charCount: 5,
        strongCharCount: 4,
        strongBidiClasses: ['R'],
        allRect: [hebrewX - spaceW, 0, hebrewW + spaceW, 19],
        strongRect: [hebrewX, 0, hebrewW, 19],
        intraRunOrder: 'rtl',
      },
      {
        runIndex: 1,
        kind: 'anchor',
        widget: 'chip',
        startOffset: anchorOffset,
        endOffset: anchorOffset,
        charCount: 1,
        allRect: bounds,
        strongRect: bounds,
        widgetBounds: bounds,
      },
      {
        runIndex: 2,
        kind: 'text',
        text: authored.insertions[2].text,
        startOffset: 6,
        endOffset: 14,
        charCount: 9,
        strongCharCount: 7,
        strongBidiClasses: ['AL'],
        allRect: [arabicX - spaceW, 0, arabicW + 2 * spaceW, 19],
        strongRect: [arabicX, 0, arabicW, 19],
        intraRunOrder: 'rtl',
      },
    ];
    measuredVisualOrder = [
      { runIndex: 2, kind: 'text', label: authored.insertions[2].text, xMin: arabicX, xMax: arabicX + arabicW },
      { runIndex: 1, kind: 'anchor', label: 'chip', xMin: chipX, xMax: chipX + chipW },
      { runIndex: 0, kind: 'text', label: authored.insertions[0].text, xMin: hebrewX, xMax: hebrewX + hebrewW },
    ];
  }

  const png = encodePng(width, height, rgba);
  const sha256 = createHash('sha256').update(png).digest('hex');
  // Exercise negative Pango RTL width normalization in iterLocation.
  const iterLocation = [bounds[0] + bounds[2], bounds[1], -bounds[2], bounds[3]];
  return {
    png,
    sha256,
    width,
    height,
    bounds,
    iterLocation,
    liveRuns,
    bufferText,
    anchorOffset,
    runVisualBounds,
    measuredVisualOrder,
  };
}

function writeSyntheticRtlFixture(rootDir, viewports, scales, mutate) {
  const lowered = lowerExtracted(sampleRtlExtraction());
  for (const [w, h] of viewports) {
    for (const s of scales) {
      const dir = join(rootDir, `${w}-${s}`);
      mkdirSync(dir, { recursive: true });
      const planCopy = structuredClone(lowered);
      mutate?.('lowered', { w, h, s, lowered: planCopy });
      writeFileSync(join(dir, 'lowered.json'), `${JSON.stringify(planCopy, null, 2)}\n`);
      for (const mode of ['source', 'target', 'repeat', 'moved']) {
        const frame = syntheticRtlFrame(w, h, s, mode);
        const meta = {
          gtk: '4.24.1',
          mode,
          direction: 'rtl',
          directionInfo: {
            widgetDirection: 'rtl',
            defaultWidgetDirection: 'ltr',
            pangoContextBaseDir: 'rtl',
            bufferStrongBaseDir: 'rtl',
            pangoAutoDir: true,
            pangoResolvedDir: 'rtl',
            pangoUnknownGlyphs: 0,
            pangoFontsUsed: ['DejaVu Sans 12'],
            justification: 'left',
          },
          bufferText: frame.bufferText,
          bufferCharCount: frame.bufferText.length,
          liveRuns: frame.liveRuns,
          anchorWidget: 'chip',
          anchorOffset: frame.anchorOffset,
          iterLocation: frame.iterLocation,
          iterWindowLocation: frame.iterLocation,
          bounds: { chip: frame.bounds },
          runVisualBounds: frame.runVisualBounds,
          measuredVisualOrder: frame.measuredVisualOrder,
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
        mutate?.(mode, { w, h, s, record, syntheticRtlFrame });
        writeFileSync(join(dir, `${mode}.png`), record.png);
        writeFileSync(join(dir, `${mode}.json`), `${JSON.stringify(record.meta, null, 2)}\n`);
      }
    }
  }
}

test('RTL Hebrew/Arabic fixture lowers through shared lower.mjs with direction rtl and distinct moved plan', () => {
  assert.equal(authored.direction, 'rtl');
  const registry = compile();
  const { fact, target, repeat, moved, hashes } = lowerExtracted(sampleRtlExtraction(), registry);
  assert.equal(fact.meaning, 'flow.inline');
  assert.equal(fact.fields.direction, 'rtl');
  assert.deepEqual(fact.fields.runs, [
    { kind: 'text', text: 'שלום ' },
    { kind: 'anchor', widget: 'chip' },
    { kind: 'text', text: ' العربية ' },
  ]);
  assert.equal(target.operation, 'text-child-anchor');
  assert.equal(target.fields.direction, 'rtl');
  assert.equal(hashes.repeat, hashes.target);
  assert.notEqual(hashes.moved, hashes.target);
  assert.deepEqual(moved.fields.runs, [
    { kind: 'text', text: 'שלום ' },
    { kind: 'text', text: ' العربية ' },
    { kind: 'anchor', widget: 'chip' },
  ]);
  assert.equal(moved.fields.direction, 'rtl');

  const root = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-rtl-lower-'));
  try {
    const extracted = sampleRtlExtraction();
    for (const width of [390, 1440]) {
      for (const scale of [1, 2]) {
        const dir = join(root, `${width}-${scale}`);
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, 'read.json'), `${JSON.stringify(extracted)}\n`);
      }
    }
    const summary = lowerDirectory(root, registry);
    assert.equal(summary.cases.length, 4);
    for (const entry of summary.cases) {
      assert.equal(entry.hashes.repeat, entry.hashes.target);
      assert.notEqual(entry.hashes.moved, entry.hashes.repeat);
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('normalizeRect handles Pango RTL negative widths and scoreEvidence passes on valid synthetic RTL fixture', () => {
  assert.deepEqual(normalizeRect([120, 3, -24, 12]), [96, 3, 24, 12]);
  assert.deepEqual(normalizeRect([96, 3, 24, 12]), [96, 3, 24, 12]);

  const viewports = [[180, 32], [240, 40]];
  const scales = [1, 2];
  const goodDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-rtl-good-'));
  try {
    writeSyntheticRtlFixture(goodDir, viewports, scales);
    const report = scoreEvidence(goodDir, { authored, viewports, scales });
    assert.equal(report.ok, true, JSON.stringify(report.cases));
    assert.equal(report.direction, 'rtl');
    assert.equal(report.cases.length, 4);
    for (const entry of report.cases) {
      assert.equal(entry.ok, true);
      assert.equal(entry.comparisons.direction, 'rtl');
      assert.equal(entry.comparisons.expectedShiftDirection, 'left');
      assert.equal(entry.comparisons.boundsMovedLeft, true);
      assert.equal(entry.comparisons.boundsMovedRight, false);
      assert.equal(entry.comparisons.boundsMovedExpected, true);
      assert.equal(entry.comparisons.movedDirectionVerifiedIndependently, true);
      assert.ok(entry.comparisons.anchorShiftLogicalX < 0);
      assert.equal(entry.comparisons.pixelAnchorShiftLogicalX, entry.comparisons.anchorShiftLogicalX);
      assert.equal(entry.comparisons.iterAnchorShiftLogicalX, entry.comparisons.anchorShiftLogicalX);
      const movedRow = entry.rows.find((row) => row.mode === 'moved');
      assert.equal(movedRow.textInk.leftInk, 0);
      assert.ok(movedRow.textInk.rightInk > 0);
    }
  } finally {
    rmSync(goodDir, { recursive: true, force: true });
  }
});

test('RTL scorer rejects LTR visual order, rightward moved shift, direction-only mismatch, and missing glyphs', () => {
  const viewports = [[180, 32]];
  const scales = [1];

  // Regression 1: visual order stays LTR [0, 1, 2] even though meta.direction says rtl.
  const ltrOrderDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-rtl-ltrorder-'));
  try {
    writeSyntheticRtlFixture(ltrOrderDir, viewports, scales, (kind, ctx) => {
      if (kind === 'source') {
        ctx.record.meta.measuredVisualOrder = [
          { runIndex: 0, kind: 'text', label: 'שלום ', xMin: 10, xMax: 44 },
          { runIndex: 1, kind: 'anchor', label: 'chip', xMin: 50, xMax: 74 },
          { runIndex: 2, kind: 'text', label: ' العربية ', xMin: 80, xMax: 134 },
        ];
        ctx.record.meta.directionInfo.pangoResolvedDir = 'ltr';
        ctx.record.meta.runVisualBounds[0].intraRunOrder = 'ltr';
      }
    });
    const report = scoreEvidence(ltrOrderDir, { authored, viewports, scales });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('source-visual-order-mismatch'));
    assert.ok(report.cases[0].errors.includes('source-pango-resolved-dir-mismatch'));
    assert.ok(report.cases[0].errors.includes('source-intra-run-order-mismatch'));
  } finally {
    rmSync(ltrOrderDir, { recursive: true, force: true });
  }

  // Regression 2: moved shifts RIGHT instead of LEFT -> rejected independently by bounds, iter, pixels, and flanking.
  const wrongShiftDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-rtl-rightshift-'));
  try {
    writeSyntheticRtlFixture(wrongShiftDir, viewports, scales, (kind, ctx) => {
      if (kind === 'moved') {
        const w = ctx.w;
        const h = ctx.h;
        const rgba = Buffer.alloc(w * h * 4);
        rgba.fill(255);
        const red = parseHexColor(authored.widget.color);
        const black = [0, 0, 0];
        // Place text on left and chip to the RIGHT of target (113).
        fillRect(rgba, w, h, 20, 3, 120, 15, black);
        const bounds = [148, 3, 24, 12];
        fillRect(rgba, w, h, bounds[0], bounds[1], bounds[0] + 24, bounds[1] + 12, red);
        const png = encodePng(w, h, rgba);
        ctx.record.png = png;
        ctx.record.meta.bounds.chip = bounds;
        ctx.record.meta.iterLocation = bounds;
        ctx.record.meta.iterWindowLocation = bounds;
        ctx.record.meta.capture.sha256 = createHash('sha256').update(png).digest('hex');
      }
    });
    const report = scoreEvidence(wrongShiftDir, { authored, viewports, scales });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('moved-text-flanking'));
    assert.ok(report.cases[0].errors.includes('moved-anchor-x-not-shifted'));
    assert.ok(report.cases[0].errors.includes('moved-anchor-pixel-shift-mismatch'));
    assert.ok(report.cases[0].errors.includes('moved-anchor-iter-shift-mismatch'));
  } finally {
    rmSync(wrongShiftDir, { recursive: true, force: true });
  }

  // Regression 3: unknown glyphs or iter/bounds mismatch -> rejected.
  const badGlyphDir = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-rtl-glyph-'));
  try {
    writeSyntheticRtlFixture(badGlyphDir, viewports, scales, (kind, ctx) => {
      if (kind === 'target') {
        ctx.record.meta.directionInfo.pangoUnknownGlyphs = 4;
        ctx.record.meta.iterWindowLocation = [ctx.record.meta.bounds.chip[0] + 5, 3, 24, 12];
      }
    });
    const report = scoreEvidence(badGlyphDir, { authored, viewports, scales });
    assert.equal(report.ok, false);
    assert.ok(report.cases[0].errors.includes('target-pango-unknown-glyphs'));
    assert.ok(report.cases[0].errors.includes('target-iter-bounds-mismatch'));
  } finally {
    rmSync(badGlyphDir, { recursive: true, force: true });
  }
});
