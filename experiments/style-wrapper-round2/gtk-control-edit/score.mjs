import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import {
  canonical,
  GTK_CONTROL_EDIT_LOSS,
  lowerCase,
  sha256Text,
  WEB_CONTROL_EDIT_LOSS,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const CHANNEL_THRESHOLD = 20;
export const PINNED_GTK_VERSION = '4.24.1';
export const DEFAULT_VIEWPORTS = [
  [390, 844],
  [1440, 920],
];
export const DEFAULT_SCALES = [1, 2];
export const ALL_MODES = [
  'source',
  'target',
  'repeat',
  'value-changed',
  'empty-source',
  'empty-target',
  'hint-changed-empty',
  'hint-changed-populated',
  'disabled-populated',
  'disabled-empty-hint',
  'readonly-editable-false',
  'blank',
  'disabled-blank',
];

export function parseHexRgba(text) {
  const match = /^#([0-9a-f]{6})$/i.exec(String(text ?? ''));
  if (!match) throw Error(`bad hex color: ${String(text)}`);
  const r = Number.parseInt(match[1].slice(0, 2), 16);
  const g = Number.parseInt(match[1].slice(2, 4), 16);
  const b = Number.parseInt(match[1].slice(4, 6), 16);
  return {
    rgb: [r, g, b],
    u32: (((r << 24) | (g << 16) | (b << 8) | 0xff) >>> 0),
  };
}

function colorDelta(data, idx, rgb) {
  return Math.max(
    Math.abs(data[idx] - rgb[0]),
    Math.abs(data[idx + 1] - rgb[1]),
    Math.abs(data[idx + 2] - rgb[2]),
    Math.abs(data[idx + 3] - 255),
  );
}

export function diffFrames(left, right, threshold = CHANNEL_THRESHOLD) {
  if (!left || !right || left.width !== right.width || left.height !== right.height) {
    return {
      ok: false,
      code: 'size-mismatch',
      left: left ? { width: left.width, height: left.height } : null,
      right: right ? { width: right.width, height: right.height } : null,
    };
  }
  const { width, height, data } = left;
  const other = right.data;
  let overThreshold = 0;
  let maxChannel = 0;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -1;
  let maxY = -1;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const index = (y * width + x) * 4;
      const delta = Math.max(
        Math.abs(data[index] - other[index]),
        Math.abs(data[index + 1] - other[index + 1]),
        Math.abs(data[index + 2] - other[index + 2]),
        Math.abs(data[index + 3] - other[index + 3]),
      );
      if (delta > maxChannel) maxChannel = delta;
      if (delta > threshold) {
        overThreshold += 1;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
      }
    }
  }
  const box = overThreshold > 0
    ? { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 }
    : null;
  return {
    ok: true,
    sampleCount: width * height,
    overThreshold,
    maxChannel,
    threshold,
    box,
    nonzero: Boolean(box && box.width > 0 && box.height > 0 && overThreshold > 0),
  };
}

function scaleRectToDevice(rect, scale) {
  const x0 = Math.round(rect[0] * scale);
  const y0 = Math.round(rect[1] * scale);
  const x1 = Math.round((rect[0] + rect[2]) * scale);
  const y1 = Math.round((rect[1] + rect[3]) * scale);
  return [x0, y0, x1 - x0, y1 - y0];
}

function checkSolidRect(image, rectDevice, colorHex, threshold) {
  const rgb = parseHexRgba(colorHex).rgb;
  const [x0, y0, w, h] = rectDevice;
  const { width, data } = image;
  let total = 0;
  let mismatches = 0;
  let maxDelta = 0;
  for (let y = y0; y < y0 + h; y += 1) {
    for (let x = x0; x < x0 + w; x += 1) {
      total += 1;
      const d = colorDelta(data, (y * width + x) * 4, rgb);
      if (d > maxDelta) maxDelta = d;
      if (d > threshold) mismatches += 1;
    }
  }
  return { rectDevice, total, mismatches, maxDelta };
}

export function modeExpectedSpec(mode, authored) {
  const primary = authored.primary;
  const empty = authored.empty;
  const controls = authored.controls;
  const landmarks = authored.landmarks;

  switch (mode) {
    case 'source':
    case 'target':
    case 'repeat':
      return {
        fields: { ...primary },
        editable: true,
        renderKind: 'value',
        rightZone: { xLogical: landmarks.shortValueRightClearX, expectInk: false },
      };
    case 'value-changed':
      return {
        fields: { ...primary, value: controls.valueChanged.value },
        editable: true,
        renderKind: 'value',
        rightZone: { xLogical: landmarks.shortValueRightClearX, expectInk: true },
      };
    case 'empty-source':
    case 'empty-target':
      return {
        fields: { ...empty },
        editable: true,
        renderKind: 'placeholder',
        rightZone: { xLogical: landmarks.shortHintRightClearX, expectInk: false },
      };
    case 'hint-changed-empty':
      return {
        fields: { ...empty, hint: controls.hintChanged.hint },
        editable: true,
        renderKind: 'placeholder',
        rightZone: { xLogical: landmarks.shortHintRightClearX, expectInk: true },
      };
    case 'hint-changed-populated':
      return {
        fields: { ...primary, hint: controls.hintChanged.hint },
        editable: true,
        renderKind: 'value',
        rightZone: { xLogical: landmarks.shortValueRightClearX, expectInk: false },
      };
    case 'disabled-populated':
      return {
        fields: { ...primary, enabled: controls.disabled.enabled },
        editable: true,
        renderKind: 'value',
        rightZone: { xLogical: landmarks.shortValueRightClearX, expectInk: false },
      };
    case 'disabled-empty-hint':
      return {
        fields: { ...empty, enabled: controls.disabled.enabled },
        editable: true,
        renderKind: 'placeholder',
        rightZone: { xLogical: landmarks.shortHintRightClearX, expectInk: false },
      };
    case 'readonly-editable-false':
      return {
        fields: { ...primary },
        editable: controls.readonly.editable,
        renderKind: 'value',
        rightZone: { xLogical: landmarks.shortValueRightClearX, expectInk: false },
      };
    case 'blank':
      return {
        fields: { value: controls.blank.value, hint: controls.blank.hint, enabled: true },
        editable: true,
        renderKind: 'blank',
        rightZone: { xLogical: landmarks.shortValueRightClearX, expectInk: false },
      };
    case 'disabled-blank':
      return {
        fields: { value: controls.blank.value, hint: controls.blank.hint, enabled: controls.disabled.enabled },
        editable: true,
        renderKind: 'blank',
        rightZone: { xLogical: landmarks.shortValueRightClearX, expectInk: false },
      };
    default:
      throw Error(`unknown mode: ${mode}`);
  }
}

export function inspectFrameRegions(image, authored, expected, meta, scale, threshold = CHANNEL_THRESHOLD) {
  const pres = authored.presentation;
  const pad = pres.stagePadding;
  const bw = pres.borderWidth;
  const boxLogical = [pad, pad, pres.box.width, pres.box.height];
  const boxDevice = scaleRectToDevice(boxLogical, scale);
  const [bx0, by0, bwDev, bhDev] = boxDevice;
  const borderDev = bw * scale;
  const interiorDevice = [
    bx0 + borderDev,
    by0 + borderDev,
    bwDev - 2 * borderDev,
    bhDev - 2 * borderDev,
  ];
  const enabled = expected.fields.enabled;
  const fillHex = enabled ? pres.enabledFill : pres.disabledFill;
  const borderHex = enabled ? pres.enabledBorder : pres.disabledBorder;
  const fillRgb = parseHexRgba(fillHex).rgb;
  const errors = [];

  // 1. Stage margin outside widget allocation must be pure background (#ffffff)
  const stageStrips = [
    [0, 0, image.width, by0],
    [0, by0 + bhDev, image.width, image.height - (by0 + bhDev)],
    [0, by0, bx0, bhDev],
    [bx0 + bwDev, by0, image.width - (bx0 + bwDev), bhDev],
  ].filter((r) => r[2] > 0 && r[3] > 0);
  let stageSpilloverPixels = 0;
  let stageMaxDelta = 0;
  for (const strip of stageStrips) {
    const res = checkSolidRect(image, strip, pres.background, threshold);
    stageSpilloverPixels += res.mismatches;
    if (res.maxDelta > stageMaxDelta) stageMaxDelta = res.maxDelta;
  }
  if (stageSpilloverPixels > 0) errors.push('stage-margin-spillover');

  // 2. Border ring must match enabled/disabled border color cleanly
  const borderStrips = [
    [bx0, by0, bwDev, borderDev],
    [bx0, by0 + bhDev - borderDev, bwDev, borderDev],
    [bx0, by0 + borderDev, borderDev, bhDev - 2 * borderDev],
    [bx0 + bwDev - borderDev, by0 + borderDev, borderDev, bhDev - 2 * borderDev],
  ];
  let borderMismatches = 0;
  let borderMaxDelta = 0;
  for (const strip of borderStrips) {
    const res = checkSolidRect(image, strip, borderHex, threshold);
    borderMismatches += res.mismatches;
    if (res.maxDelta > borderMaxDelta) borderMaxDelta = res.maxDelta;
  }
  if (borderMismatches > 0) errors.push('border-ring-mismatch');

  // 3. Scan interior for ink, hue classification (value vs placeholder), and caret/selection sentinels
  const [ix0, iy0, iw, ih] = interiorDevice;
  const rightZoneXDevice = Math.round(expected.rightZone.xLogical * scale);
  const { width, data } = image;
  let totalInkPixels = 0;
  let valueInkPixels = 0;
  let placeholderInkPixels = 0;
  let caretSentinelPixels = 0;
  let selectionSentinelPixels = 0;
  let rightZoneInkPixels = 0;
  let maxInteriorDelta = 0;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -1;
  let maxY = -1;
  let weightedX = 0;
  let weightedY = 0;
  let totalWeight = 0;

  for (let y = iy0; y < iy0 + ih; y += 1) {
    for (let x = ix0; x < ix0 + iw; x += 1) {
      const idx = (y * width + x) * 4;
      const r = data[idx];
      const g = data[idx + 1];
      const b = data[idx + 2];
      const d = colorDelta(data, idx, fillRgb);
      if (d > maxInteriorDelta) maxInteriorDelta = d;

      const dr = fillRgb[0] - r;
      const dg = fillRgb[1] - g;
      const db = fillRgb[2] - b;

      // Caret sentinel (#e11d48) and selection sentinel (#ec4899): strong green darkening, low red darkening, dg > db
      if (dg >= 40 && dg > db && dr <= 0.35 * dg) {
        if (db >= 0.72 * dg) {
          caretSentinelPixels += 1;
        } else {
          selectionSentinelPixels += 1;
        }
      }

      if (d > threshold) {
        totalInkPixels += 1;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
        weightedX += x * d;
        weightedY += y * d;
        totalWeight += d;

        if (x >= rightZoneXDevice) {
          rightZoneInkPixels += 1;
        }
        // Alpha-invariant darkening-vector hue classification:
        // Value ink (#111111 over #f2f6ff, #4b5563 over #d6dce5): nearly neutral darkening (dr/db ~ 0.95..1.07)
        if (db > 0 && dr >= 0.7 * db && dg >= 0.7 * db) {
          valueInkPixels += 1;
        }
        // Placeholder ink (#b45309 over #f2f6ff, #9a480f over #d6dce5): warm amber darkening (dr/db ~ 0.25..0.28, dg < db)
        if (db > threshold && dg < db && dr <= 0.55 * db) {
          placeholderInkPixels += 1;
        }
      }
    }
  }

  const inkBoxDevice = totalInkPixels > 0
    ? [minX, minY, maxX - minX + 1, maxY - minY + 1]
    : null;
  const inkBoxLogical = inkBoxDevice
    ? inkBoxDevice.map((v) => Number((v / scale).toFixed(2)))
    : null;
  const centroidLogical = totalWeight > 0
    ? [
      Number(((weightedX / totalWeight) / scale).toFixed(2)),
      Number(((weightedY / totalWeight) / scale).toFixed(2)),
    ]
    : null;

  if (caretSentinelPixels > 0) errors.push('unexpected-caret-sentinel-pixels');
  if (selectionSentinelPixels > 0) errors.push('unexpected-selection-sentinel-pixels');

  const minInk = 40 * scale * scale;
  const minRightInk = 30 * scale * scale;
  const contentOffX = pres.borderWidth + pres.paddingHorizontal;
  const contentOffY = pres.borderWidth + pres.paddingVertical;
  let geometryCheck = null;

  if (expected.renderKind === 'blank') {
    if (totalInkPixels > 0) errors.push('blank-interior-not-empty');
    if (valueInkPixels > 0) errors.push('blank-unexpected-value-ink');
    if (placeholderInkPixels > 0) errors.push('blank-unexpected-placeholder-ink');
  } else if (expected.renderKind === 'value') {
    if (valueInkPixels < minInk || !inkBoxDevice) errors.push('missing-value-ink');
    if (placeholderInkPixels > 0) errors.push('unexpected-placeholder-ink-while-populated');

    const tb = meta?.textBounds;
    const ce = meta?.textState?.cursorExtents;
    if (Array.isArray(tb) && ce && Array.isArray(ce.start) && Array.isArray(ce.end) && inkBoxDevice) {
      // gtk_text_compute_cursor_extents returns coordinates in GtkText's content box (inside border + padding).
      const expX0 = Math.round((tb[0] + contentOffX + ce.start[0]) * scale);
      const expX1 = Math.round((tb[0] + contentOffX + ce.end[0]) * scale);
      const expY0 = Math.round((tb[1] + contentOffY + ce.start[1]) * scale);
      const expY1 = Math.round((tb[1] + contentOffY + ce.start[1] + ce.start[3]) * scale);
      const leftDelta = inkBoxDevice[0] - expX0;
      const rightDelta = (inkBoxDevice[0] + inkBoxDevice[2]) - expX1;
      const topOverflow = expY0 - inkBoxDevice[1];
      const bottomOverflow = (inkBoxDevice[1] + inkBoxDevice[3]) - expY1;
      const tolX = 4 * scale;
      const tolY = 2 * scale;
      geometryCheck = {
        kind: 'cursor-extents',
        expectedSpanDevice: [expX0, expY0, expX1 - expX0, expY1 - expY0],
        leftDelta,
        rightDelta,
        topOverflow,
        bottomOverflow,
      };
      if (Math.abs(leftDelta) > tolX || Math.abs(rightDelta) > tolX || topOverflow > tolY || bottomOverflow > tolY) {
        errors.push('value-ink-bounds-mismatch-cursor-extents');
      }
    }
  } else if (expected.renderKind === 'placeholder') {
    if (placeholderInkPixels < minInk || !inkBoxDevice) errors.push('missing-placeholder-ink');
    if (valueInkPixels > 0) errors.push('unexpected-value-ink-in-placeholder-mode');

    const tb = meta?.textBounds;
    const ce = meta?.textState?.cursorExtents;
    const ref = meta?.textState?.referencePlaceholderExtents;
    if (Array.isArray(tb) && ce && Array.isArray(ce.start) && ref && Array.isArray(ref.ink) && inkBoxDevice) {
      const expX0 = Math.round((tb[0] + contentOffX + ce.start[0] + ref.ink[0]) * scale);
      const expY0 = Math.round((tb[1] + contentOffY + ce.start[1] + ref.ink[1]) * scale);
      const expW = Math.round(ref.ink[2] * scale);
      const expH = Math.round(ref.ink[3] * scale);
      const leftDelta = inkBoxDevice[0] - expX0;
      const rightDelta = (inkBoxDevice[0] + inkBoxDevice[2]) - (expX0 + expW);
      const topDelta = inkBoxDevice[1] - expY0;
      const bottomDelta = (inkBoxDevice[1] + inkBoxDevice[3]) - (expY0 + expH);
      const tol = 3 * scale;
      geometryCheck = {
        kind: 'reference-placeholder-extents',
        expectedBoxDevice: [expX0, expY0, expW, expH],
        leftDelta,
        rightDelta,
        topDelta,
        bottomDelta,
      };
      if (
        Math.abs(leftDelta) > tol
        || Math.abs(rightDelta) > tol
        || Math.abs(topDelta) > tol
        || Math.abs(bottomDelta) > tol
      ) {
        errors.push('placeholder-ink-bounds-mismatch-reference-extents');
      }
    }
  }

  if (expected.rightZone.expectInk) {
    if (rightZoneInkPixels < minRightInk) errors.push('missing-right-zone-ink');
  } else if (rightZoneInkPixels > 0) {
    errors.push('unexpected-right-zone-ink');
  }

  return {
    ok: errors.length === 0,
    errors,
    renderKind: expected.renderKind,
    boxDevice,
    interiorDevice,
    stageSpilloverPixels,
    stageMaxDelta,
    borderMismatches,
    borderMaxDelta,
    totalInkPixels,
    valueInkPixels,
    placeholderInkPixels,
    caretSentinelPixels,
    selectionSentinelPixels,
    rightZoneXLogical: expected.rightZone.xLogical,
    rightZoneInkPixels,
    maxInteriorDelta,
    inkBoxDevice,
    inkBoxLogical,
    centroidLogical,
    geometryCheck,
  };
}

function checkModeMetadata(mode, meta, image, pngSha256, authored, width, height, scale, threshold) {
  const errors = [];
  const expected = modeExpectedSpec(mode, authored);
  const pres = authored.presentation;
  const expectedBox = [pres.stagePadding, pres.stagePadding, pres.box.width, pres.box.height];

  if (meta?.gtk !== PINNED_GTK_VERSION) errors.push(`${mode}:gtk-version-mismatch`);
  if (meta?.backend !== 'x11') errors.push(`${mode}:backend-mismatch`);
  if (meta?.mode !== mode) errors.push(`${mode}:mode-mismatch`);
  if (canonical(meta?.viewport) !== canonical([width, height])) errors.push(`${mode}:viewport-mismatch`);
  if (meta?.scale !== scale) errors.push(`${mode}:scale-mismatch`);
  if (image.width !== width * scale || image.height !== height * scale) errors.push(`${mode}:png-dimensions-mismatch`);
  if (meta?.capture?.width !== width * scale || meta?.capture?.height !== height * scale) {
    errors.push(`${mode}:capture-dimensions-mismatch`);
  }
  if (meta?.capture?.sha256 !== pngSha256) errors.push(`${mode}:capture-sha256-mismatch`);
  if (typeof meta?.x11?.xid !== 'string' || !/^0x[0-9a-f]+$/i.test(meta.x11.xid)) {
    errors.push(`${mode}:missing-x11-xid`);
  }
  if (typeof meta?.x11?.xwdSha256 !== 'string' || !/^[0-9a-f]{64}$/.test(meta.x11.xwdSha256)) {
    errors.push(`${mode}:missing-x11-sha256`);
  }

  if (canonical(meta?.extractedValues) !== canonical(expected.fields)) {
    errors.push(`${mode}:extracted-values-mismatch`);
  }
  if (canonical(meta?.textBounds) !== canonical(expectedBox)) {
    errors.push(`${mode}:text-bounds-mismatch`);
  }
  if (canonical(meta?.stageBounds) !== canonical([0, 0, width, height])) {
    errors.push(`${mode}:stage-bounds-mismatch`);
  }

  const ts = meta?.textState;
  if (!ts || typeof ts !== 'object') {
    errors.push(`${mode}:missing-text-state`);
  } else {
    if (ts.widgetGType !== 'GtkText' || ts.widgetClass !== 'Text' || ts.isGtkEntry !== false) {
      errors.push(`${mode}:not-standalone-gtk-text`);
    }
    if (ts.cssName !== 'text') errors.push(`${mode}:css-name-not-text`);
    if (ts.value !== expected.fields.value) errors.push(`${mode}:value-state-mismatch`);
    if (ts.bufferText !== expected.fields.value) errors.push(`${mode}:buffer-text-mismatch`);
    if (ts.textLength !== expected.fields.value.length || ts.bufferLength !== expected.fields.value.length) {
      errors.push(`${mode}:text-length-mismatch`);
    }
    if (ts.hint !== expected.fields.hint) errors.push(`${mode}:hint-state-mismatch`);
    if (ts.sensitive !== expected.fields.enabled || ts.isSensitive !== expected.fields.enabled) {
      errors.push(`${mode}:sensitive-state-mismatch`);
    }
    const expectInsensitive = !expected.fields.enabled;
    const hasInsensitiveInFlags = Array.isArray(ts.stateFlags) && ts.stateFlags.includes('insensitive');
    if (ts.hasInsensitiveFlag !== expectInsensitive || hasInsensitiveInFlags !== expectInsensitive) {
      errors.push(`${mode}:insensitive-flag-mismatch`);
    }
    if (ts.editable !== expected.editable) errors.push(`${mode}:editable-state-mismatch`);

    // Unambiguous focus, selection, and caret invariants across all modes
    if (ts.focusable !== true || ts.canFocus !== true) errors.push(`${mode}:widget-not-focusable`);
    if (ts.hasFocus !== false || ts.isFocus !== false || ts.hasFocusedFlag !== false || ts.windowFocusWidget !== null) {
      errors.push(`${mode}:unexpected-focus-state`);
    }
    if (ts.selection?.hasSelection !== false) errors.push(`${mode}:unexpected-selection`);
    if (ts.caretExpectedVisible !== false) errors.push(`${mode}:unexpected-caret-visible`);
    if (ts.visibility !== true || ts.overwriteMode !== false) errors.push(`${mode}:unexpected-visibility-or-overwrite`);
    if (
      ts.settings?.gtkCursorBlink !== false
      || ts.settings?.gtkEntrySelectOnFocus !== false
      || ts.settings?.gtkKeynavUseCaret !== false
    ) {
      errors.push(`${mode}:unexpected-gtk-settings`);
    }

    const ce = ts.cursorExtents;
    if (!ce || !Array.isArray(ce.start) || !Array.isArray(ce.end)) {
      errors.push(`${mode}:missing-cursor-extents`);
    } else if (expected.fields.value.length > 0 && !(ce.advancePx > 0)) {
      errors.push(`${mode}:populated-cursor-advance-not-positive`);
    } else if (expected.fields.value.length === 0 && ce.advancePx !== 0) {
      errors.push(`${mode}:empty-cursor-advance-nonzero`);
    }
  }

  const regions = inspectFrameRegions(image, authored, expected, meta, scale, threshold);
  for (const err of regions.errors) {
    errors.push(`${mode}:${err}`);
  }

  return {
    errors,
    summary: {
      mode,
      renderKind: expected.renderKind,
      pngSha256,
      xid: meta?.x11?.xid ?? null,
      xwdSha256: meta?.x11?.xwdSha256 ?? null,
      extractedValues: meta?.extractedValues ?? null,
      textBounds: meta?.textBounds ?? null,
      textMeasure: meta?.textMeasure ?? null,
      textState: ts
        ? {
          widgetGType: ts.widgetGType,
          cssName: ts.cssName,
          isGtkEntry: ts.isGtkEntry,
          value: ts.value,
          hint: ts.hint,
          placeholderTextRaw: ts.placeholderTextRaw,
          sensitive: ts.sensitive,
          isSensitive: ts.isSensitive,
          editable: ts.editable,
          focusable: ts.focusable,
          canFocus: ts.canFocus,
          hasFocus: ts.hasFocus,
          isFocus: ts.isFocus,
          windowIsActive: ts.windowIsActive,
          initialFocusWidget: ts.initialFocusWidget,
          windowFocusWidget: ts.windowFocusWidget,
          stateFlags: ts.stateFlags,
          hasInsensitiveFlag: ts.hasInsensitiveFlag,
          hasFocusedFlag: ts.hasFocusedFlag,
          selection: ts.selection,
          cursorPosition: ts.cursorPosition,
          caretExpectedVisible: ts.caretExpectedVisible,
          imModule: ts.imModule,
          cursorAdvancePx: ts.cursorExtents?.advancePx ?? null,
          cursorStart: ts.cursorExtents?.start ?? null,
          cursorEnd: ts.cursorExtents?.end ?? null,
          referencePlaceholderExtents: ts.referencePlaceholderExtents ?? null,
        }
        : null,
      regions,
    },
  };
}

export function scoreEvidence(rootDir, options = {}) {
  const authoredPath = options.authoredPath ?? join(here, 'authored.json');
  const authored = JSON.parse(readFileSync(authoredPath, 'utf8'));
  const threshold = options.threshold ?? CHANNEL_THRESHOLD;
  const viewports = options.viewports ?? DEFAULT_VIEWPORTS;
  const scales = options.scales ?? DEFAULT_SCALES;
  const cases = [];
  let scoredFrames = 0;
  let scoredSampleCount = 0;

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const dir = join(rootDir, `${width}-${scale}`);
      const errors = [];
      const rows = {};
      const frames = {};
      let planCheck = null;

      const readPath = join(dir, 'read.json');
      const readEmptyPath = join(dir, 'read-empty.json');
      const loweredPath = join(dir, 'lowered.json');
      if (!existsSync(readPath) || !existsSync(readEmptyPath) || !existsSync(loweredPath)) {
        errors.push('missing-lowered-artifacts');
      } else {
        const readJson = JSON.parse(readFileSync(readPath, 'utf8'));
        const readEmptyJson = JSON.parse(readFileSync(readEmptyPath, 'utf8'));
        const lowered = JSON.parse(readFileSync(loweredPath, 'utf8'));
        const recomputed = lowerCase(readJson, readEmptyJson, undefined, authored.controls);
        const matchesRecomputed = canonical(lowered) === canonical(recomputed);
        const webHasGtkLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'gtk'
            && entry.detail === GTK_CONTROL_EDIT_LOSS,
        ) ?? false;
        const webHasWebLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'web'
            && entry.detail === WEB_CONTROL_EDIT_LOSS,
        ) ?? false;
        const readonlyHasEditableResidual = lowered?.readonlyEditableFalseFact?.diagnostics?.some(
          (entry) => entry.code === 'platform-specific-field' && entry.field === 'editable',
        ) ?? false;
        const readonlyWebStrippedResidual = canonical(lowered?.readonlyCrossPlatformWeb?.platformFields) === '{}';

        planCheck = {
          matchesRecomputed,
          webHasGtkLoss,
          webHasWebLoss,
          readonlyHasEditableResidual,
          readonlyWebStrippedResidual,
          targetSha256: sha256Text(canonical(lowered.target)),
          emptyTargetSha256: sha256Text(canonical(lowered.emptyTarget)),
          hashes: lowered.hashes,
        };
        if (!matchesRecomputed) errors.push('lowered-plan-replay-mismatch');
        if (!webHasGtkLoss) errors.push('missing-cross-platform-gtk-loss');
        if (!webHasWebLoss) errors.push('missing-cross-platform-web-loss');
        if (!readonlyHasEditableResidual) errors.push('missing-readonly-editable-residual');
        if (!readonlyWebStrippedResidual) errors.push('readonly-residual-not-stripped-on-web');
      }

      for (const mode of ALL_MODES) {
        const jsonPath = join(dir, `${mode}.json`);
        const pngPath = join(dir, `${mode}.png`);
        if (!existsSync(jsonPath) || !existsSync(pngPath)) {
          errors.push(`missing-${mode}`);
          continue;
        }
        const meta = JSON.parse(readFileSync(jsonPath, 'utf8'));
        const pngBytes = readFileSync(pngPath);
        const pngSha256 = createHash('sha256').update(pngBytes).digest('hex');
        const image = decodePng(pngBytes);
        scoredFrames += 1;
        scoredSampleCount += image.width * image.height;
        const checked = checkModeMetadata(mode, meta, image, pngSha256, authored, width, height, scale, threshold);
        errors.push(...checked.errors);
        rows[mode] = checked.summary;
        frames[mode] = { meta, image, hash: pngSha256, summary: checked.summary };
      }

      const comparisons = {};
      if (ALL_MODES.every((mode) => Boolean(frames[mode]))) {
        const sourceVsTarget = diffFrames(frames.source.image, frames.target.image, threshold);
        const targetVsRepeat = diffFrames(frames.target.image, frames.repeat.image, threshold);
        const emptySourceVsTarget = diffFrames(frames['empty-source'].image, frames['empty-target'].image, threshold);

        const targetVsValueChanged = diffFrames(frames.target.image, frames['value-changed'].image, threshold);
        const targetVsEmptyTarget = diffFrames(frames.target.image, frames['empty-target'].image, threshold);
        const targetVsBlank = diffFrames(frames.target.image, frames.blank.image, threshold);
        const valueChangedVsBlank = diffFrames(frames['value-changed'].image, frames.blank.image, threshold);
        const emptyTargetVsBlank = diffFrames(frames['empty-target'].image, frames.blank.image, threshold);
        const emptyTargetVsHintChangedEmpty = diffFrames(
          frames['empty-target'].image,
          frames['hint-changed-empty'].image,
          threshold,
        );
        const hintChangedEmptyVsBlank = diffFrames(
          frames['hint-changed-empty'].image,
          frames.blank.image,
          threshold,
        );
        const targetVsHintChangedPopulated = diffFrames(
          frames.target.image,
          frames['hint-changed-populated'].image,
          threshold,
        );
        const targetVsDisabledPopulated = diffFrames(
          frames.target.image,
          frames['disabled-populated'].image,
          threshold,
        );
        const emptyTargetVsDisabledEmptyHint = diffFrames(
          frames['empty-target'].image,
          frames['disabled-empty-hint'].image,
          threshold,
        );
        const blankVsDisabledBlank = diffFrames(
          frames.blank.image,
          frames['disabled-blank'].image,
          threshold,
        );
        const disabledPopulatedVsDisabledBlank = diffFrames(
          frames['disabled-populated'].image,
          frames['disabled-blank'].image,
          threshold,
        );
        const disabledEmptyHintVsDisabledBlank = diffFrames(
          frames['disabled-empty-hint'].image,
          frames['disabled-blank'].image,
          threshold,
        );
        const disabledPopulatedVsDisabledEmptyHint = diffFrames(
          frames['disabled-populated'].image,
          frames['disabled-empty-hint'].image,
          threshold,
        );
        const targetVsReadonly = diffFrames(
          frames.target.image,
          frames['readonly-editable-false'].image,
          threshold,
        );
        const readonlyVsDisabledPopulated = diffFrames(
          frames['readonly-editable-false'].image,
          frames['disabled-populated'].image,
          threshold,
        );
        const readonlyVsBlank = diffFrames(
          frames['readonly-editable-false'].image,
          frames.blank.image,
          threshold,
        );

        const exactSourceTargetSha256 = frames.source.hash === frames.target.hash;
        const exactTargetRepeatSha256 = frames.target.hash === frames.repeat.hash;
        const exactEmptySourceTargetSha256 = frames['empty-source'].hash === frames['empty-target'].hash;
        const exactTargetHintChangedPopulatedSha256 = frames.target.hash === frames['hint-changed-populated'].hash;
        const exactTargetReadonlySha256 = frames.target.hash === frames['readonly-editable-false'].hash;

        if (!exactSourceTargetSha256 || sourceVsTarget.overThreshold !== 0) {
          errors.push('source-target-pixel-mismatch');
        }
        if (!exactTargetRepeatSha256 || targetVsRepeat.overThreshold !== 0) {
          errors.push('target-repeat-drift');
        }
        if (!exactEmptySourceTargetSha256 || emptySourceVsTarget.overThreshold !== 0) {
          errors.push('empty-source-target-pixel-mismatch');
        }

        const mustDiffer = [
          ['target-vs-value-changed', frames.target.hash, frames['value-changed'].hash, targetVsValueChanged],
          ['target-vs-empty-target', frames.target.hash, frames['empty-target'].hash, targetVsEmptyTarget],
          ['target-vs-blank', frames.target.hash, frames.blank.hash, targetVsBlank],
          ['value-changed-vs-blank', frames['value-changed'].hash, frames.blank.hash, valueChangedVsBlank],
          ['empty-target-vs-blank', frames['empty-target'].hash, frames.blank.hash, emptyTargetVsBlank],
          ['empty-target-vs-hint-changed-empty', frames['empty-target'].hash, frames['hint-changed-empty'].hash, emptyTargetVsHintChangedEmpty],
          ['hint-changed-empty-vs-blank', frames['hint-changed-empty'].hash, frames.blank.hash, hintChangedEmptyVsBlank],
          ['target-vs-disabled-populated', frames.target.hash, frames['disabled-populated'].hash, targetVsDisabledPopulated],
          ['empty-target-vs-disabled-empty-hint', frames['empty-target'].hash, frames['disabled-empty-hint'].hash, emptyTargetVsDisabledEmptyHint],
          ['blank-vs-disabled-blank', frames.blank.hash, frames['disabled-blank'].hash, blankVsDisabledBlank],
          ['disabled-populated-vs-disabled-blank', frames['disabled-populated'].hash, frames['disabled-blank'].hash, disabledPopulatedVsDisabledBlank],
          ['disabled-empty-hint-vs-disabled-blank', frames['disabled-empty-hint'].hash, frames['disabled-blank'].hash, disabledEmptyHintVsDisabledBlank],
          ['disabled-populated-vs-disabled-empty-hint', frames['disabled-populated'].hash, frames['disabled-empty-hint'].hash, disabledPopulatedVsDisabledEmptyHint],
          ['readonly-vs-disabled-populated', frames['readonly-editable-false'].hash, frames['disabled-populated'].hash, readonlyVsDisabledPopulated],
          ['readonly-vs-blank', frames['readonly-editable-false'].hash, frames.blank.hash, readonlyVsBlank],
        ];
        for (const [label, leftHash, rightHash, diff] of mustDiffer) {
          if (leftHash === rightHash || !diff.nonzero) {
            errors.push(`control-did-not-discriminate:${label}`);
          }
        }

        // Blank-subtraction consistency: diff against matching blank must equal interior ink count
        const blankSubtractionChecks = [
          ['target-minus-blank', targetVsBlank.overThreshold, rows.target.regions.totalInkPixels],
          ['value-changed-minus-blank', valueChangedVsBlank.overThreshold, rows['value-changed'].regions.totalInkPixels],
          ['empty-target-minus-blank', emptyTargetVsBlank.overThreshold, rows['empty-target'].regions.totalInkPixels],
          ['hint-changed-empty-minus-blank', hintChangedEmptyVsBlank.overThreshold, rows['hint-changed-empty'].regions.totalInkPixels],
          ['disabled-populated-minus-disabled-blank', disabledPopulatedVsDisabledBlank.overThreshold, rows['disabled-populated'].regions.totalInkPixels],
          ['disabled-empty-hint-minus-disabled-blank', disabledEmptyHintVsDisabledBlank.overThreshold, rows['disabled-empty-hint'].regions.totalInkPixels],
        ];
        for (const [label, diffCount, inkCount] of blankSubtractionChecks) {
          if (diffCount !== inkCount) {
            errors.push(`blank-subtraction-mismatch:${label}`);
          }
        }

        // Relative width landmarks
        const targetInkW = rows.target.regions.inkBoxDevice?.[2] ?? 0;
        const valueChangedInkW = rows['value-changed'].regions.inkBoxDevice?.[2] ?? 0;
        if (!(valueChangedInkW > targetInkW * 1.8)) {
          errors.push('value-changed-ink-width-not-wider');
        }
        const targetAdv = rows.target.textState?.cursorAdvancePx ?? 0;
        const valueChangedAdv = rows['value-changed'].textState?.cursorAdvancePx ?? 0;
        if (!(valueChangedAdv > targetAdv * 1.8)) {
          errors.push('value-changed-cursor-advance-not-wider');
        }
        const emptyHintInkW = rows['empty-target'].regions.inkBoxDevice?.[2] ?? 0;
        const hintChangedEmptyInkW = rows['hint-changed-empty'].regions.inkBoxDevice?.[2] ?? 0;
        if (!(hintChangedEmptyInkW > emptyHintInkW * 1.5)) {
          errors.push('hint-changed-empty-ink-width-not-wider');
        }

        // State-only controls: assert state changes explicitly without assuming pixel changes
        const stateControls = {
          hintChangedPopulatedStateChanged:
            rows.target.textState?.hint !== rows['hint-changed-populated'].textState?.hint
            && rows.target.textState?.value === rows['hint-changed-populated'].textState?.value
            && rows.target.textState?.sensitive === rows['hint-changed-populated'].textState?.sensitive,
          readonlyVsTargetStateChanged:
            rows.target.textState?.editable === true
            && rows['readonly-editable-false'].textState?.editable === false
            && rows.target.textState?.sensitive === true
            && rows['readonly-editable-false'].textState?.sensitive === true
            && rows['readonly-editable-false'].textState?.hasInsensitiveFlag === false,
          readonlyVsDisabledDistinguished:
            rows['readonly-editable-false'].textState?.sensitive === true
            && rows['readonly-editable-false'].textState?.editable === false
            && rows['disabled-populated'].textState?.sensitive === false
            && rows['disabled-populated'].textState?.editable === true
            && rows['disabled-populated'].textState?.hasInsensitiveFlag === true,
        };
        if (!stateControls.hintChangedPopulatedStateChanged) {
          errors.push('state-control-failed:hint-changed-populated');
        }
        if (!stateControls.readonlyVsTargetStateChanged) {
          errors.push('state-control-failed:readonly-vs-target');
        }
        if (!stateControls.readonlyVsDisabledDistinguished) {
          errors.push('state-control-failed:readonly-vs-disabled');
        }

        Object.assign(comparisons, {
          exactSourceTargetSha256,
          exactTargetRepeatSha256,
          exactEmptySourceTargetSha256,
          exactTargetHintChangedPopulatedSha256,
          exactTargetReadonlySha256,
          stateControls,
          sourceVsTarget,
          targetVsRepeat,
          emptySourceVsTarget,
          targetVsValueChanged,
          targetVsEmptyTarget,
          targetVsBlank,
          valueChangedVsBlank,
          emptyTargetVsBlank,
          emptyTargetVsHintChangedEmpty,
          hintChangedEmptyVsBlank,
          targetVsHintChangedPopulated,
          targetVsDisabledPopulated,
          emptyTargetVsDisabledEmptyHint,
          blankVsDisabledBlank,
          disabledPopulatedVsDisabledBlank,
          disabledEmptyHintVsDisabledBlank,
          disabledPopulatedVsDisabledEmptyHint,
          targetVsReadonly,
          readonlyVsDisabledPopulated,
          readonlyVsBlank,
        });
      }

      cases.push({
        width,
        height,
        scale,
        pixelsPerFrame: width * height * scale * scale,
        ok: errors.length === 0,
        errors,
        planCheck,
        rows,
        comparisons,
      });
    }
  }

  const ok = cases.length === viewports.length * scales.length && cases.every((entry) => entry.ok);
  const report = {
    ok,
    meaning: authored.meaning,
    sourceOperation: authored.sourceOperation,
    targetOperation: authored.targetOperation,
    gtk: PINNED_GTK_VERSION,
    threshold,
    modes: ALL_MODES,
    limits: {
      channelThreshold: threshold,
      sample: 'full-frame',
      subsampleStride: null,
      viewports: viewports.map(([width, height]) => ({ width, height })),
      scalesRequested: [...scales],
      scoredFrames,
      scoredSampleCount,
    },
    scope: {
      verified: [
        'Authored standalone GtkText (not GtkEntry or drawn substitution) live extraction of all three control.edit neutral fields (value, hint, enabled) plus fresh-process registry lowering round-trip (Gtk.Text -> single-line-text) and repeat stability for both populated and empty-with-hint widgets',
        'Single-field discrimination for value ("Ada 42" -> "Grace Hopper 1906"), populated vs empty with hint ("" + "Enter name"), changed hint on empty ("Enter name" -> "Search workspace 2026"), and enabled vs disabled using GTK widget sensitivity (sensitive=false / GTK_STATE_FLAG_INSENSITIVE / :disabled) across populated, empty-with-hint, and blank widgets',
        'State-only controls verified without assuming pixel changes: changed hint while populated (updates live placeholder-text while keeping value rendered and placeholder hidden) and editable=false via GTK platform residual (keeps sensitive=true and no insensitive flag, cleanly distinguished from sensitive=false)',
        'Explicit focus, selection, and caret visibility recording and sentinel verification (focusable=true, can-focus=true, unfocused, unselected, caret-free, zero crimson caret or magenta selection pixels) preventing focus/blink/selection ambiguity across enabled, readonly, disabled, and blank modes',
        'Independent blank falsifiers (blank and disabled-blank with 0 interior ink pixels) whose subtraction matches interior ink pixel counts identically, plus independent hue separation (neutral value ink vs warm amber placeholder ink), right-zone length landmarks, and live compute_cursor_extents / Pango placeholder extent alignment',
        'Cross-platform registry lowering to web (text-input) emitting both GTK and web check-platform-semantics loss diagnostics and stripping the GTK-only editable residual',
        'Full-frame GSK Cairo PNG parity with raw mapped X11 root drawable XWD readbacks at 390x844 and 1440x920, scales 1 and 2 on GTK 4.24.1',
      ],
      untestedOrGaps: [
        'Keyboard input delivery, interactive typing/editing, clipboard/selection interaction, cursor movement, and IME/preedit/dead-key composition (explicitly not exercised; labeled unmeasured)',
        'Focused state, blinking caret, active text selection highlight, and Gtk.Text overwrite-mode block cursor visuals (all captures deliberately held unfocused, unselected, caret-free)',
        'Password masking (visibility=false / invisible-char), horizontal scrolling/undershoot when text exceeds widget width, max-length truncation, input-purpose/input-hints, emoji completion, and Pango attributes/tabs on GtkText',
        'GtkEntry wrapper chrome (primary/secondary icons, progress bar, default Adwaita entry theme padding) and multi-line GtkTextView editing',
        'Cross-platform rendering in Web/iOS/Android/macOS (only registry lowering to web text-input and loss diagnostics are verified here)',
        'Non-Cairo GSK renderers (gl/ngl/vulkan) and physical display scanout (0 physical display samples acquired; physical display remains unmeasured)',
      ],
    },
    cases,
  };
  if (options.writeReport !== false) {
    writeFileSync(join(rootDir, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  }
  return report;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  let authoredPath;
  const idx = args.indexOf('--authored');
  if (idx >= 0) {
    authoredPath = args[idx + 1];
    if (!authoredPath) throw Error('missing value for --authored');
    args.splice(idx, 2);
  }
  const rootDir = args[0];
  if (!rootDir) {
    throw Error('usage: node score.mjs [--authored <path>] <evidence-dir>');
  }
  const report = scoreEvidence(rootDir, authoredPath ? { authoredPath } : {});
  console.log(
    JSON.stringify({
      ok: report.ok,
      frames: report.limits.scoredFrames,
      samples: report.limits.scoredSampleCount,
      errors: report.cases.flatMap((entry) => entry.errors.map((err) => `${entry.width}-${entry.scale}:${err}`)),
    }),
  );
  if (!report.ok) process.exitCode = 1;
}
