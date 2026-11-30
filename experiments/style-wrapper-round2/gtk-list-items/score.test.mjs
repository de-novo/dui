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
  isNonPositionalDataKeys,
  modeExpectedSpec,
  parseHexRgba,
  rowBandRectsLogical,
  scoreEvidence,
} from './score.mjs';
import { verifyListItemsDisplay } from './verify-display.mjs';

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

function syntheticRowLabelWidth(label) {
  // Deterministic widths matching our landmark regions:
  // North (~40), Oak (~24), Cedar Report (~108 -> x=30..138), Export Archive 2026 (~160 -> x=30..190).
  const table = {
    North: 40,
    Oak: 24,
    'Cedar Report': 108,
    'Export Archive 2026': 160,
  };
  return table[label] ?? Math.min(240, label.length * 8);
}

function renderSyntheticListFrame(width, height, scale, items, override = {}) {
  const pres = authored.presentation;
  const w = width * scale;
  const h = height * scale;
  const rgba = Buffer.alloc(w * h * 4);
  const bg = parseHexRgba(pres.background).rgb;
  const fillRgb = parseHexRgba(pres.listFill).rgb;
  const borderRgb = parseHexRgba(
    override.injectSentinel ? pres.activeSentinelColor : pres.listBorder,
  ).rgb;
  const inkRgb = parseHexRgba(pres.textColor).rgb;

  fillRect(rgba, w, [0, 0, w, h], bg);
  const pad = pres.stagePadding;
  const bw = pres.borderWidth;
  const boxX = pad * scale;
  const boxY = pad * scale;
  const boxW = pres.box.width * scale;
  const boxH = pres.box.height * scale;
  const bwDev = bw * scale;

  fillRect(rgba, w, [boxX, boxY, boxW, boxH], borderRgb);
  fillRect(rgba, w, [boxX + bwDev, boxY + bwDev, boxW - 2 * bwDev, boxH - 2 * bwDev], fillRgb);

  const bands = rowBandRectsLogical(authored);
  for (let i = 0; i < items.length; i += 1) {
    const label = items[i];
    const band = bands[i];
    const textW = syntheticRowLabelWidth(label);
    const x0 = band[0] + pres.rowPaddingHorizontal;
    const y0 = band[1] + 12;
    const glyphCount = Math.max(1, Math.floor(textW / 8));
    for (let g = 0; g < glyphCount; g += 1) {
      const gx = (x0 + g * 8) * scale;
      // Distinct per-character pattern so different strings never produce identical band bytes.
      const chCode = label.charCodeAt(g % label.length);
      const glyphH = 12 + (chCode % 3);
      fillRect(rgba, w, [gx, y0 * scale, 6 * scale, glyphH * scale], inkRgb, 1);
    }
  }
  return { width: w, height: h, data: rgba };
}

function makeSyntheticRowsMeta(mode, expected) {
  const pres = authored.presentation;
  const bands = rowBandRectsLogical(authored);
  return expected.fields.items.map((text, i) => {
    const band = bands[i];
    const childX = band[0] + pres.rowPaddingHorizontal;
    const childW = band[2] - 2 * pres.rowPaddingHorizontal;
    const textW = syntheticRowLabelWidth(text);
    const glyphCount = Math.max(1, Math.floor(textW / 8));
    const inkW = (glyphCount - 1) * 8 + 6;
    const modelObjId = mode === 'source'
      ? `string-obj-${i + 1}`
      : (mode === 'live-reordered'
        ? ['model-item-1', 'model-item-3', 'model-item-2', 'model-item-4'][i]
        : `model-item-${i + 1}`);
    return {
      siblingIndex: i,
      position: i,
      rowWidgetGType: 'GtkListItemWidget',
      rowCssName: 'row',
      rowStateFlags: ['dir-ltr'],
      rowBounds: band,
      childWidgetGType: 'GtkLabel',
      childCssName: 'label',
      rowWidgetId: `row-widget-${i + 1}`,
      listItemId: `list-item-${i + 1}`,
      bindCount: mode === 'live-reordered' && (i === 1 || i === 2) ? 2 : 1,
      boundKeysHistory: mode === 'live-reordered' && (i === 1 || i === 2)
        ? [authored.primary.keys[i], expected.fields.keys[i]]
        : [expected.fields.keys[i]],
      boundText: text,
      itemKey: expected.fields.keys[i],
      modelObjectId: modelObjId,
      keySource: expected.keySource,
      childBounds: [childX, band[1], childW, band[3]],
      childLayout: {
        ink: [0, 2, inkW, 14],
        logical: [0, 0, inkW + 2, 19],
        offsets: [0, 10],
      },
    };
  });
}

function makeSyntheticLiveReorderProbe(afterRows) {
  const bands = rowBandRectsLogical(authored);
  return {
    mutationMethod: 'Gio.ListStore.splice',
    swapIndices: [1, 2],
    fixedIndices: [0, 3],
    movedKeysBefore: ['rec-42', 'rec-88'],
    fixedKeys: ['rec-71', 'rec-19'],
    before: {
      items: [...authored.primary.items],
      keys: [...authored.primary.keys],
      rowWidgetIds: ['row-widget-1', 'row-widget-2', 'row-widget-3', 'row-widget-4'],
      listItemIds: ['list-item-1', 'list-item-2', 'list-item-3', 'list-item-4'],
      modelObjectIds: ['model-item-1', 'model-item-2', 'model-item-3', 'model-item-4'],
      rowBounds: bands,
      factoryCounts: { setup: 4, bind: 4, unbind: 0, teardown: 0 },
    },
    after: {
      items: afterRows.map((r) => r.boundText),
      keys: afterRows.map((r) => r.itemKey),
      rowWidgetIds: afterRows.map((r) => r.rowWidgetId),
      listItemIds: afterRows.map((r) => r.listItemId),
      modelObjectIds: afterRows.map((r) => r.modelObjectId),
      rowBounds: bands,
      factoryCounts: { setup: 4, bind: 6, unbind: 2, teardown: 0 },
    },
    factoryDelta: { setup: 0, bind: 2, unbind: 2, teardown: 0 },
    movedItemsPreservedKeyPair: true,
    movedModelObjectsPreservedIdentity: true,
    fixedModelObjectsPreservedIdentity: true,
    fixedRowWidgetsPreserved: true,
    rowReuse: {
      classification: 'recycled-row-widgets-across-keys',
      reboundAcrossKeys: [
        { rowWidgetId: 'row-widget-2', beforeKey: 'rec-42', afterKey: 'rec-88', beforePosition: 1, afterPosition: 1 },
        { rowWidgetId: 'row-widget-3', beforeKey: 'rec-88', afterKey: 'rec-42', beforePosition: 2, afterPosition: 2 },
      ],
      sameWidgetFollowedItem: [],
      newlyCreatedOnMoved: [],
    },
    eventsDuringReorder: [
      { seq: 9, event: 'unbind', rowWidgetId: 'row-widget-2', itemKey: 'rec-42' },
      { seq: 10, event: 'unbind', rowWidgetId: 'row-widget-3', itemKey: 'rec-88' },
      { seq: 11, event: 'bind', rowWidgetId: 'row-widget-2', itemKey: 'rec-88', wasWidgetReused: true },
      { seq: 12, event: 'bind', rowWidgetId: 'row-widget-3', itemKey: 'rec-42', wasWidgetReused: true },
    ],
  };
}

function buildSyntheticDataset(rootDir, mutateMode = null) {
  const pres = authored.presentation;
  const viewports = [[390, 844], [1440, 920]];
  const scales = [1, 2];

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const dir = join(rootDir, `${width}-${scale}`);
      mkdirSync(dir, { recursive: true });
      const readPayload = {
        operation: 'Gtk.ListView',
        values: { items: [...authored.primary.items], keys: [...authored.primary.keys] },
      };
      writeFileSync(join(dir, 'read.json'), JSON.stringify(readPayload, null, 2));
      const lowered = lowerCase(readPayload);
      writeFileSync(join(dir, 'lowered.json'), JSON.stringify(lowered, null, 2));

      const rowLogModes = {};
      for (const mode of ALL_MODES) {
        const expected = modeExpectedSpec(mode, authored);
        const override = mutateMode ? (mutateMode(mode, width, scale, expected) || {}) : {};
        const renderItems = override.renderItems ?? expected.fields.items;
        const frame = renderSyntheticListFrame(width, height, scale, renderItems, override);
        const pngBytes = encodePng(frame.width, frame.height, frame.data);
        const pngSha256 = createHash('sha256').update(pngBytes).digest('hex');
        const xwd = encodeSyntheticXwd(frame.width, frame.height, frame.data);
        const xwdSha256 = createHash('sha256').update(xwd).digest('hex');

        const rowsMeta = makeSyntheticRowsMeta(mode, expected);
        const liveProbe = expected.expectLiveReorderProbe ? makeSyntheticLiveReorderProbe(rowsMeta) : null;

        const record = {
          gtk: '4.24.1',
          backend: 'x11',
          mode,
          viewport: [width, height],
          scale,
          extractedValues: expected.fields,
          listViewState: {
            widgetClass: 'ListView',
            widgetGType: override.widgetGType ?? 'GtkListView',
            isPlainGtkListView: (override.widgetGType ?? 'GtkListView') === 'GtkListView',
            cssName: 'listview',
            cssClasses: ['view'],
            orientation: 'vertical',
            showSeparators: false,
            singleClickActivate: false,
            enableRubberband: false,
            modelGType: 'GtkNoSelection',
            innerModelGType: expected.innerModelGType,
            modelNItems: expected.fields.items.length,
            factoryGType: 'GtkSignalListItemFactory',
            directChildCount: expected.fields.items.length,
            rowCount: expected.fields.items.length,
            focusable: false,
            canFocus: false,
            hasFocus: false,
            isFocus: false,
            stateFlags: ['dir-ltr'],
            windowIsActive: true,
            initialFocusWidget: null,
            windowFocusWidget: null,
            rows: rowsMeta,
          },
          stageBounds: [0, 0, width, height],
          listViewBounds: [pres.stagePadding, pres.stagePadding, pres.box.width, pres.box.height],
          listViewMeasure: {
            horizontal: { min: pres.box.width, nat: pres.box.width },
            vertical: { min: pres.box.height, nat: pres.box.height },
          },
          factoryLifecycle: {
            setupCount: expected.fields.items.length,
            bindCount: mode === 'live-reordered' ? 6 : expected.fields.items.length,
            unbindCount: mode === 'live-reordered' ? 2 : 0,
            teardownCount: 0,
          },
          liveReorderProbe: liveProbe,
          capture: {
            width: frame.width,
            height: frame.height,
            logicalWidth: width,
            logicalHeight: height,
            scaleFactor: scale,
            renderer: 'GskCairoRenderer',
            sha256: pngSha256,
          },
          x11: { xid: '0x1200001', xwdSha256 },
        };
        if (override.mutateRecord) override.mutateRecord(record);

        writeFileSync(join(dir, `${mode}.png`), pngBytes);
        writeFileSync(join(dir, `${mode}.xwd.gz`), gzipSync(xwd, { mtime: 0 }));
        writeFileSync(join(dir, `${mode}.json`), JSON.stringify(record, null, 2));
        rowLogModes[mode] = { extractedValues: record.extractedValues };
      }
      writeFileSync(
        join(dir, 'row-log.json'),
        JSON.stringify({ gtk: '4.24.1', backend: 'x11', viewport: [width, height], scale, modes: rowLogModes }, null, 2),
      );
    }
  }
}

test('scoreEvidence and verifyListItemsDisplay pass cleanly on complete synthetic 28-frame dataset', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-list-items-score-ok-'));
  try {
    buildSyntheticDataset(root);
    const report = scoreEvidence(root);
    assert.equal(report.ok, true, JSON.stringify(report.cases.map((c) => c.errors)));
    assert.equal(report.limits.scoredFrames, 28);
    for (const c of report.cases) {
      assert.equal(c.comparisons.exactSourceTargetSha256, true);
      assert.equal(c.comparisons.exactTargetRepeatSha256, true);
      assert.equal(c.comparisons.exactTargetRekeyedSha256, true);
      assert.equal(c.comparisons.exactReorderedVsLiveReorderedSha256, true);
      assert.equal(c.comparisons.reorderedMovement.ok, true);
      assert.equal(c.comparisons.liveReorderedMovement.ok, true);
      assert.equal(c.comparisons.reorderedMovement.crossBandAtoB.overThreshold, 0);
      assert.equal(c.comparisons.reorderedMovement.crossBandBtoA.overThreshold, 0);
      assert.equal(c.comparisons.keyControls.pixelsAreIdentity, false);
    }
    const disp = verifyListItemsDisplay(root);
    assert.equal(disp.ok, true);
    assert.equal(disp.frames, 28);
    assert.equal(disp.differences, 0);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scoreEvidence catches unmoved reorder pixels, positional keys, crimson sentinel, and non-GtkListView substitution', () => {
  assert.equal(isNonPositionalDataKeys(['0', '1', '2', '3'], ['A', 'B', 'C', 'D']), false);
  assert.equal(isNonPositionalDataKeys(['row-0', 'row-1'], ['A', 'B']), false);
  assert.equal(isNonPositionalDataKeys(['rec-71', 'rec-42'], ['North', 'Oak']), true);

  // If reordered pixels fail to actually move rows 1 and 2, independent pixel movement check MUST fail!
  const rootUnmoved = mkdtempSync(join(tmpdir(), 'gtk-list-items-score-unmoved-'));
  try {
    buildSyntheticDataset(rootUnmoved, (mode) => (
      mode === 'reordered' ? { renderItems: authored.primary.items } : null
    ));
    const report = scoreEvidence(rootUnmoved, { writeReport: false });
    assert.equal(report.ok, false);
    const allErrors = report.cases.flatMap((c) => c.errors);
    assert.ok(allErrors.some((e) => e.includes('reordered:moved-band-1-did-not-change')));
    assert.ok(allErrors.some((e) => e.includes('reordered:cross-band-1-to-2-translation-mismatch')));
  } finally {
    rmSync(rootUnmoved, { recursive: true, force: true });
  }

  // Crimson focus/selection sentinel and GtkListBox substitution MUST fail!
  const rootBad = mkdtempSync(join(tmpdir(), 'gtk-list-items-score-bad-'));
  try {
    buildSyntheticDataset(rootBad, (mode) => (
      mode === 'target' ? { injectSentinel: true, widgetGType: 'GtkListBox' } : null
    ));
    const report = scoreEvidence(rootBad, { writeReport: false });
    assert.equal(report.ok, false);
    const allErrors = report.cases.flatMap((c) => c.errors);
    assert.ok(allErrors.some((e) => e.includes('target:not-native-gtk-listview')));
    assert.ok(allErrors.some((e) => e.includes('target:unexpected-active-focus-or-selection-sentinel-pixels')));
  } finally {
    rmSync(rootBad, { recursive: true, force: true });
  }
});
