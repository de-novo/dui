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
import {
  ALL_MODES,
  modeExpectedSpec,
  parseHexRgba,
  scoreEvidence,
} from './score.mjs';
import { verifyControlEditDisplay } from './verify-display.mjs';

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

function fillRect(rgba, frameW, rect, rgb, alpha = 1) {
  const [x0, y0, w, h] = rect;
  for (let y = y0; y < y0 + h; y += 1) {
    for (let x = x0; x < x0 + w; x += 1) {
      const idx = (y * frameW + x) * 4;
      if (alpha >= 1) {
        rgba[idx] = rgb[0];
        rgba[idx + 1] = rgb[1];
        rgba[idx + 2] = rgb[2];
        rgba[idx + 3] = 255;
      } else {
        rgba[idx] = Math.round(rgba[idx] * (1 - alpha) + rgb[0] * alpha);
        rgba[idx + 1] = Math.round(rgba[idx + 1] * (1 - alpha) + rgb[1] * alpha);
        rgba[idx + 2] = Math.round(rgba[idx + 2] * (1 - alpha) + rgb[2] * alpha);
        rgba[idx + 3] = 255;
      }
    }
  }
}

function syntheticAdvancePx(text) {
  return text.length * 8;
}

function renderSyntheticTextFrame(width, height, scale, expected, override = {}) {
  const pres = authored.presentation;
  const w = width * scale;
  const h = height * scale;
  const rgba = Buffer.alloc(w * h * 4);
  const bg = parseHexRgba(pres.background).rgb;
  fillRect(rgba, w, [0, 0, w, h], bg);

  const enabled = override.renderEnabled ?? expected.fields.enabled;
  const fillRgb = parseHexRgba(enabled ? pres.enabledFill : pres.disabledFill).rgb;
  const borderRgb = parseHexRgba(enabled ? pres.enabledBorder : pres.disabledBorder).rgb;
  const pad = pres.stagePadding;
  const bw = pres.borderWidth;
  const boxX = pad * scale;
  const boxY = pad * scale;
  const boxW = pres.box.width * scale;
  const boxH = pres.box.height * scale;
  const bwDev = bw * scale;

  fillRect(rgba, w, [boxX, boxY, boxW, boxH], borderRgb);
  fillRect(rgba, w, [boxX + bwDev, boxY + bwDev, boxW - 2 * bwDev, boxH - 2 * bwDev], fillRgb);

  const renderKind = override.renderKind ?? expected.renderKind;
  const textStr = override.renderText ?? (renderKind === 'value' ? expected.fields.value : expected.fields.hint);
  if (renderKind !== 'blank' && textStr.length > 0) {
    const inkHex = renderKind === 'value'
      ? (enabled ? pres.enabledTextColor : pres.disabledTextColor)
      : (enabled ? pres.enabledPlaceholderColor : pres.disabledPlaceholderColor);
    const inkRgb = parseHexRgba(inkHex).rgb;
    const startX = (pad + bw + pres.paddingHorizontal) * scale;
    const startY = (pad + bw + pres.paddingVertical + 3) * scale;
    for (let i = 0; i < textStr.length; i += 1) {
      const ch = textStr.charCodeAt(i);
      if (ch === 32) continue;
      const gx = startX + i * 8 * scale;
      // Draw crisp glyph bar plus antialiased 1px fringe (alpha=0.12) to exercise hue classifier on faint edges
      fillRect(rgba, w, [gx, startY, 6 * scale, 12 * scale], inkRgb, 1);
      fillRect(rgba, w, [gx + 6 * scale, startY, 1 * scale, 12 * scale], inkRgb, 0.12);
    }
  }

  if (override.injectCaret) {
    const caretRgb = parseHexRgba(pres.caretSentinelColor).rgb;
    fillRect(rgba, w, [(pad + bw + pres.paddingHorizontal) * scale, (pad + bw + pres.paddingVertical) * scale, 2 * scale, 16 * scale], caretRgb);
  }
  if (override.injectSelection) {
    const selRgb = parseHexRgba(pres.selectionSentinelColor).rgb;
    fillRect(rgba, w, [(pad + bw + pres.paddingHorizontal + 4) * scale, (pad + bw + pres.paddingVertical) * scale, 24 * scale, 16 * scale], selRgb);
  }

  return { width: w, height: h, data: rgba };
}

function writeSyntheticEvidence(root, overrides = {}, viewports = [[390, 844], [1440, 920]], scales = [1, 2]) {
  const primaryRead = {
    operation: 'Gtk.Text',
    values: { ...authored.primary },
  };
  const emptyRead = {
    operation: 'Gtk.Text',
    values: { ...authored.empty },
  };
  const lowered = lowerCase(primaryRead, emptyRead, undefined, authored.controls);
  const pres = authored.presentation;
  const expectedBox = [pres.stagePadding, pres.stagePadding, pres.box.width, pres.box.height];

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const dir = join(root, `${width}-${scale}`);
      mkdirSync(dir, { recursive: true });
      writeFileSync(join(dir, 'read.json'), `${JSON.stringify(primaryRead, null, 2)}\n`);
      writeFileSync(join(dir, 'read-empty.json'), `${JSON.stringify(emptyRead, null, 2)}\n`);
      writeFileSync(join(dir, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);

      for (const mode of ALL_MODES) {
        const expected = modeExpectedSpec(mode, authored);
        const ov = overrides[mode] ?? {};
        const frame = renderSyntheticTextFrame(width, height, scale, expected, ov);
        const png = encodePng(frame.width, frame.height, frame.data);
        const pngSha = createHash('sha256').update(png).digest('hex');
        const xwd = encodeSyntheticXwd(frame.width, frame.height, frame.data);
        const xwdSha = createHash('sha256').update(xwd).digest('hex');

        writeFileSync(join(dir, `${mode}.png`), png);
        writeFileSync(join(dir, `${mode}.xwd.gz`), gzipSync(xwd, { mtime: 0 }));

        const val = expected.fields.value;
        const hint = expected.fields.hint;
        const enabled = expected.fields.enabled;
        const adv = syntheticAdvancePx(val);
        const hintW = syntheticAdvancePx(hint);
        const flags = enabled ? ['dir-ltr'] : ['dir-ltr', 'insensitive'];

        const textState = {
          widgetClass: 'Text',
          widgetGType: 'GtkText',
          isGtkEntry: false,
          cssName: 'text',
          cssClasses: [],
          childWidgetTypes: [],
          bufferType: 'EntryBuffer',
          bufferText: val,
          bufferLength: val.length,
          textLength: val.length,
          value: val,
          placeholderTextRaw: hint || null,
          hint,
          sensitive: enabled,
          isSensitive: enabled,
          editable: expected.editable,
          focusable: true,
          canFocus: true,
          hasFocus: false,
          isFocus: false,
          stateFlags: flags,
          hasInsensitiveFlag: !enabled,
          hasFocusedFlag: false,
          windowIsActive: false,
          initialFocusWidget: null,
          windowFocusWidget: null,
          selection: { hasSelection: false, start: 0, end: 0 },
          cursorPosition: 0,
          caretExpectedVisible: false,
          visibility: true,
          overwriteMode: false,
          maxLength: 0,
          widthChars: pres.widthChars,
          xalign: pres.xalign,
          propagateTextWidth: false,
          truncateMultiline: true,
          inputPurpose: 'free-form',
          inputHints: 0,
          imModule: null,
          settings: {
            gtkCursorBlink: false,
            gtkEntrySelectOnFocus: false,
            gtkKeynavUseCaret: false,
          },
          cursorExtents: {
            start: [0, 0, 0, 19],
            end: [adv, 0, 0, 19],
            advancePx: adv,
            positions: [],
          },
          referencePlaceholderExtents: hint
            ? { ink: [0, 3, hintW, 12], logical: [0, 0, hintW, 19] }
            : null,
          ...(ov.textState ?? {}),
        };

        const meta = {
          gtk: '4.24.1',
          backend: 'x11',
          mode,
          viewport: [width, height],
          scale,
          extractedValues: ov.extractedValues ?? expected.fields,
          textState,
          stageBounds: [0, 0, width, height],
          textBounds: expectedBox,
          textMeasure: {
            horizontal: { min: pres.box.width, nat: pres.box.width },
            vertical: { min: pres.box.height, nat: pres.box.height },
          },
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

test('scoreEvidence and verifyControlEditDisplay pass on synthetic 52-frame evidence including state-only controls', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-edit-score-ok-'));
  try {
    writeSyntheticEvidence(root);
    const report = scoreEvidence(root);
    assert.equal(report.ok, true, JSON.stringify(report.cases.map((c) => c.errors)));
    assert.equal(report.limits.scoredFrames, 52);
    assert.equal(report.cases[0].comparisons.exactSourceTargetSha256, true);
    assert.equal(report.cases[0].comparisons.exactTargetRepeatSha256, true);
    assert.equal(report.cases[0].comparisons.exactEmptySourceTargetSha256, true);
    // State-only controls pass even with 0 pixel diff
    assert.equal(report.cases[0].comparisons.targetVsHintChangedPopulated.overThreshold, 0);
    assert.equal(report.cases[0].comparisons.targetVsReadonly.overThreshold, 0);
    assert.equal(report.cases[0].comparisons.stateControls.hintChangedPopulatedStateChanged, true);
    assert.equal(report.cases[0].comparisons.stateControls.readonlyVsTargetStateChanged, true);
    assert.equal(report.cases[0].comparisons.stateControls.readonlyVsDisabledDistinguished, true);

    const display = verifyControlEditDisplay(root);
    assert.equal(display.ok, true);
    assert.equal(display.frames, 52);
    assert.equal(display.differences, 0);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects blank frame substituted into target or placeholder substituted into target', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-edit-wrong-ink-'));
  try {
    writeSyntheticEvidence(
      root,
      {
        target: { renderKind: 'blank' },
        'empty-target': { renderKind: 'value', renderText: 'Enter name' },
      },
      [[390, 844]],
      [1],
    );
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('target:missing-value-ink'));
    assert.ok(errs.includes('empty-target:missing-placeholder-ink'));
    assert.ok(errs.includes('empty-target:unexpected-value-ink-in-placeholder-mode'));
    assert.ok(errs.includes('control-did-not-discriminate:target-vs-blank'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects stray caret or selection sentinel pixels and non-empty blank control', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-edit-caret-'));
  try {
    writeSyntheticEvidence(
      root,
      {
        blank: { injectCaret: true },
        target: { injectSelection: true },
      },
      [[390, 844]],
      [1],
    );
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('blank:unexpected-caret-sentinel-pixels'));
    assert.ok(errs.includes('blank:blank-interior-not-empty'));
    assert.ok(errs.includes('target:unexpected-selection-sentinel-pixels'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects GtkEntry substitution, focus ambiguity, and conflating editable with sensitive', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-edit-state-'));
  try {
    writeSyntheticEvidence(
      root,
      {
        source: { textState: { widgetGType: 'GtkEntry', isGtkEntry: true } },
        target: { textState: { hasFocus: true, caretExpectedVisible: true } },
        'readonly-editable-false': { textState: { sensitive: false, isSensitive: false, hasInsensitiveFlag: true, stateFlags: ['dir-ltr', 'insensitive'] } },
      },
      [[390, 844]],
      [1],
    );
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('source:not-standalone-gtk-text'));
    assert.ok(errs.includes('target:unexpected-focus-state'));
    assert.ok(errs.includes('target:unexpected-caret-visible'));
    assert.ok(errs.includes('readonly-editable-false:sensitive-state-mismatch'));
    assert.ok(errs.includes('readonly-editable-false:insensitive-flag-mismatch'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
