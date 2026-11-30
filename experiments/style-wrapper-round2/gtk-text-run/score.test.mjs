import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { encodePng } from '../../renderer-geometry-visible/png.mjs';
import { lowerCase } from './lower.mjs';
import { ALL_MODES, modeExpectedFields, parseHexRgba, scoreEvidence } from './score.mjs';
import { verifyTextRunDisplay } from './verify-display.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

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

function renderSyntheticTextFrame(width, height, scale, boxLogical, patternSeed) {
  const w = width * scale;
  const h = height * scale;
  const rgba = Buffer.alloc(w * h * 4);
  const bg = parseHexRgba(authored.presentation.background).rgb;
  const fg = parseHexRgba(authored.presentation.textColor).rgb;
  for (let i = 0; i < w * h; i += 1) {
    rgba[i * 4] = bg[0];
    rgba[i * 4 + 1] = bg[1];
    rgba[i * 4 + 2] = bg[2];
    rgba[i * 4 + 3] = 255;
  }
  const x0 = Math.round(boxLogical[0] * scale);
  const y0 = Math.round(boxLogical[1] * scale);
  const x1 = Math.round((boxLogical[0] + boxLogical[2]) * scale);
  const y1 = Math.round((boxLogical[1] + boxLogical[3]) * scale);
  for (let py = y0; py < y1; py += 1) {
    for (let px = x0; px < x1; px += 1) {
      // Draw a deterministic glyph-like stripe pattern that varies with patternSeed
      const relX = px - x0;
      const relY = py - y0;
      const border = px === x0 || px === x1 - 1 || py === y0 || py === y1 - 1;
      const stripe = ((relX + patternSeed * 3) % (5 + (patternSeed % 3))) < 2 && relY >= scale;
      if (border || stripe) {
        const idx = (py * w + px) * 4;
        rgba[idx] = fg[0];
        rgba[idx + 1] = fg[1];
        rgba[idx + 2] = fg[2];
        rgba[idx + 3] = 255;
      }
    }
  }
  return { width: w, height: h, data: rgba };
}

function syntheticMetricsForMode(mode) {
  const base = {
    logical: [0, 0, 140, 22],
    ink: [1, 3, 138, 16],
    baseline: 17,
    glyphs: 16,
    seed: 1,
    fonts: [{ family: 'DejaVu Sans', sizePx: 18, weight: 400, style: 'normal', describe: 'DejaVu Sans 13.5', describeAbsolute: 'DejaVu Sans 18px' }],
    levels: [0, 1],
  };
  switch (mode) {
    case 'source':
    case 'target':
    case 'repeat':
    case 'language-changed':
    case 'direction-rtl-auto':
      return base;
    case 'text-changed':
      return { ...base, logical: [0, 0, 195, 22], ink: [1, 3, 193, 16], glyphs: 21, seed: 2 };
    case 'font-size':
      return {
        ...base,
        logical: [0, 0, 218, 34],
        ink: [2, 4, 214, 26],
        baseline: 26,
        seed: 3,
        fonts: [{ family: 'DejaVu Sans', sizePx: 28, weight: 400, style: 'normal', describe: 'DejaVu Sans 21', describeAbsolute: 'DejaVu Sans 28px' }],
      };
    case 'font-fallback':
      return {
        ...base,
        logical: [0, 0, 162, 22],
        ink: [1, 3, 160, 16],
        seed: 4,
        fonts: [
          { family: 'DejaVu Sans Mono', sizePx: 18, weight: 400, style: 'normal', describe: 'DejaVu Sans Mono 13.5', describeAbsolute: 'DejaVu Sans Mono 18px' },
          { family: 'DejaVu Sans', sizePx: 18, weight: 400, style: 'normal', describe: 'DejaVu Sans 13.5', describeAbsolute: 'DejaVu Sans 18px' },
        ],
      };
    case 'direction-rtl-explicit':
      return { ...base, seed: 5, levels: [1, 2, 1] };
    case 'neutral-ltr-source':
    case 'neutral-ltr-target':
      return { ...base, logical: [0, 0, 102, 22], ink: [1, 3, 100, 16], glyphs: 12, seed: 6, levels: [0] };
    case 'neutral-rtl':
      return { ...base, logical: [0, 0, 102, 22], ink: [1, 3, 100, 16], glyphs: 12, seed: 7, levels: [1, 2, 1, 2, 1] };
    default:
      throw Error(mode);
  }
}

function buildSyntheticEvidence(dir, viewports = [[390, 200]], scales = [1, 2]) {
  const primaryRead = { operation: 'Gtk.Label', values: structuredClone(authored.primary) };
  const neutralRead = { operation: 'Gtk.Label', values: structuredClone(authored.neutral) };
  const lowered = lowerCase(primaryRead, neutralRead);
  const pad = authored.presentation.stagePadding;

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const sub = join(dir, `${width}-${scale}`);
      mkdirSync(sub, { recursive: true });
      writeFileSync(join(sub, 'read.json'), `${JSON.stringify(primaryRead, null, 2)}\n`);
      writeFileSync(join(sub, 'read-neutral.json'), `${JSON.stringify(neutralRead, null, 2)}\n`);
      writeFileSync(join(sub, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);

      for (const mode of ALL_MODES) {
        const expected = modeExpectedFields(mode, authored);
        const m = syntheticMetricsForMode(mode);
        const inkBoxWindow = [pad + m.ink[0], pad + m.ink[1], m.ink[2], m.ink[3]];
        const image = renderSyntheticTextFrame(width, height, scale, inkBoxWindow, m.seed);
        const png = encodePng(image.width, image.height, image.data);
        const pngSha256 = createHash('sha256').update(png).digest('hex');
        const xwd = encodeSyntheticXwd(image.width, image.height, image.data);
        const xwdSha256 = createHash('sha256').update(xwd).digest('hex');

        writeFileSync(join(sub, `${mode}.png`), png);
        writeFileSync(join(sub, `${mode}.xwd.gz`), gzipSync(xwd, { mtime: 0 }));

        const record = {
          gtk: '4.24.1',
          pango: '1.58.0',
          backend: 'x11',
          mode,
          viewport: [width, height],
          scale,
          requestedAutoDir: mode === 'direction-rtl-explicit' ? false : null,
          extractedValues: expected.fields,
          requested: {
            text: expected.fields.text,
            useMarkup: false,
            useUnderline: false,
            font: { ...expected.fields.font, pangoString: `${expected.fields.font.family} ${expected.fields.font.size}px`, sizeIsAbsolute: true },
            fontSource: 'pango-attr-font-desc',
            contextFont: { family: 'sans-serif', size: 12, unit: 'px', weight: 400, style: 'normal', pangoString: 'sans-serif 12px', sizeIsAbsolute: true },
            language: expected.fields.language,
            languageSource: 'pango-attr-language',
            contextLanguage: 'c',
            widgetDirectionRaw: expected.fields.direction,
            widgetDirection: expected.fields.direction,
          },
          layout: {
            layoutSource: 'gtk_label_get_layout',
            layoutText: expected.fields.text,
            textMatchesLabel: true,
            lineCount: 1,
            autoDir: expected.autoDir,
            unknownGlyphs: 0,
            baselinePango: m.baseline * 1024,
            baselinePx: m.baseline,
            layoutOffsets: [0, 0],
            extentsPango: { ink: m.ink.map((v) => v * 1024), logical: m.logical.map((v) => v * 1024) },
            extentsPx: { ink: m.ink, logical: m.logical },
            pixelExtents: { ink: m.ink, logical: m.logical },
            contextFont: { family: 'sans-serif', size: 12, unit: 'px', weight: 400, style: 'normal', pangoString: 'sans-serif 12px', sizeIsAbsolute: true },
            contextLanguage: 'c',
            contextBaseDir: expected.fields.direction,
            widgetDirection: expected.fields.direction,
            widgetDirectionRaw: expected.fields.direction,
            defaultWidgetDirection: 'ltr',
            textStrongBaseDir: mode.startsWith('neutral-') ? 'neutral' : 'ltr',
            resolvedDirection: expected.resolvedDirection,
            layoutDirectionAt0: expected.resolvedDirection,
            runLevels: m.levels,
            totalGlyphs: m.glyphs,
            effectiveRunFonts: m.fonts,
            effectiveRunLanguages: [expected.fields.language],
            runs: m.levels.map((level, idx) => ({
              visualRunIndex: idx,
              bidiLevel: level,
              effectiveLanguage: expected.fields.language,
              effectiveFont: m.fonts[idx % m.fonts.length],
              numGlyphs: Math.max(1, Math.floor(m.glyphs / m.levels.length)),
            })),
            charPositions: [],
            tokenSpans: [],
            tokenVisualOrder: expected.tokenOrder ?? [],
          },
          labelMeasure: {
            horizontal: { min: m.logical[2], nat: m.logical[2] },
            vertical: { min: m.logical[3], nat: m.logical[3] },
          },
          labelBounds: [pad, pad, m.logical[2], m.logical[3]],
          capture: {
            width: image.width,
            height: image.height,
            logicalWidth: width,
            logicalHeight: height,
            scaleFactor: scale,
            renderer: 'GskCairoRenderer',
            sha256: pngSha256,
          },
          x11: {
            xid: '0x200001',
            xwdSha256,
          },
        };
        writeFileSync(join(sub, `${mode}.json`), `${JSON.stringify(record, null, 2)}\n`);
      }
    }
  }
}

test('scoreEvidence and verifyTextRunDisplay pass on valid synthetic evidence even when language-changed has 0 pixel diff', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'gtk-text-run-score-'));
  try {
    buildSyntheticEvidence(tmp, [[390, 200]], [1, 2]);
    const report = scoreEvidence(tmp, { viewports: [[390, 200]], scales: [1, 2] });
    assert.equal(report.ok, true, JSON.stringify(report.cases.map((c) => c.errors)));
    assert.equal(report.limits.scoredFrames, ALL_MODES.length * 2);
    // Language preservation passes with 0 pixel diff without assuming pixels must change
    assert.equal(report.cases[0].comparisons.languagePreservedInLayout, true);
    assert.equal(report.cases[0].comparisons.targetVsLanguageChanged.overThreshold, 0);

    const display = verifyTextRunDisplay(tmp, { viewports: [[390, 200]], scales: [1, 2] });
    assert.equal(display.ok, true);
    assert.equal(display.frames, ALL_MODES.length * 2);
    assert.equal(display.differences, 0);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test('scoreEvidence catches falsifier failures, blank frames, auxiliary layout, and missing language propagation', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'gtk-text-run-fail-'));
  try {
    buildSyntheticEvidence(tmp, [[390, 200]], [1]);
    const sub = join(tmp, '390-1');

    // Corrupt 1: make text-changed have identical pixels to target (falsifier failure)
    writeFileSync(join(sub, 'text-changed.png'), readFileSync(join(sub, 'target.png')));
    const tcMeta = JSON.parse(readFileSync(join(sub, 'text-changed.json'), 'utf8'));
    tcMeta.capture.sha256 = JSON.parse(readFileSync(join(sub, 'target.json'), 'utf8')).capture.sha256;
    writeFileSync(join(sub, 'text-changed.json'), `${JSON.stringify(tcMeta, null, 2)}\n`);

    // Corrupt 2: report auxiliary layout source on target
    const targetMeta = JSON.parse(readFileSync(join(sub, 'target.json'), 'utf8'));
    targetMeta.layout.layoutSource = 'auxiliary_create_pango_layout';
    writeFileSync(join(sub, 'target.json'), `${JSON.stringify(targetMeta, null, 2)}\n`);

    // Corrupt 3: fail to propagate fr language into shaped layout runs
    const langMeta = JSON.parse(readFileSync(join(sub, 'language-changed.json'), 'utf8'));
    langMeta.layout.effectiveRunLanguages = ['en-us'];
    writeFileSync(join(sub, 'language-changed.json'), `${JSON.stringify(langMeta, null, 2)}\n`);

    const report = scoreEvidence(tmp, { viewports: [[390, 200]], scales: [1], writeReport: false });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('text-changed-falsifier-failed'), errs.join(','));
    assert.ok(errs.includes('target:layout-not-from-gtk-label'), errs.join(','));
    assert.ok(errs.includes('language-changed:effective-language-mismatch'), errs.join(','));
    assert.ok(errs.includes('language-preservation-failed'), errs.join(','));
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test('scoreEvidence also passes when language-changed produces nonzero pixel diff', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'gtk-text-run-langdiff-'));
  try {
    buildSyntheticEvidence(tmp, [[390, 200]], [1]);
    const sub = join(tmp, '390-1');
    const pad = authored.presentation.stagePadding;
    const altImg = renderSyntheticTextFrame(390, 200, 1, [pad + 1, pad + 3, 138, 16], 9);
    const altPng = encodePng(altImg.width, altImg.height, altImg.data);
    const altSha = createHash('sha256').update(altPng).digest('hex');
    writeFileSync(join(sub, 'language-changed.png'), altPng);
    const langMeta = JSON.parse(readFileSync(join(sub, 'language-changed.json'), 'utf8'));
    langMeta.capture.sha256 = altSha;
    writeFileSync(join(sub, 'language-changed.json'), `${JSON.stringify(langMeta, null, 2)}\n`);

    const report = scoreEvidence(tmp, { viewports: [[390, 200]], scales: [1], writeReport: false });
    assert.equal(report.ok, true, JSON.stringify(report.cases[0].errors));
    assert.ok(report.cases[0].comparisons.targetVsLanguageChanged.overThreshold > 0);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});
