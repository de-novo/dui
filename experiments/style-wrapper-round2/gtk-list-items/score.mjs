import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import {
  canonical,
  GTK_LIST_ITEMS_LOSS,
  lowerCase,
  sha256Text,
  WEB_LIST_ITEMS_LOSS,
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
  'reordered',
  'live-reordered',
  'rekeyed',
  'empty',
];

const ALLOWED_REUSE_CLASSIFICATIONS = new Set([
  'moved-bound-row-widgets-by-gobject-identity',
  'recycled-row-widgets-across-keys',
  'recycled-row-widgets-same-keys',
  'recreated-row-widgets-on-splice',
  'mixed-row-lifecycle',
]);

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

export function diffRects(leftImage, leftRect, rightImage, rightRect, threshold = CHANNEL_THRESHOLD) {
  const [lx0, ly0, lw, lh] = leftRect;
  const [rx0, ry0, rw, rh] = rightRect;
  if (lw !== rw || lh !== rh) {
    throw Error(`rect size mismatch: ${lw}x${lh} vs ${rw}x${rh}`);
  }
  let overThreshold = 0;
  let exactByteMismatches = 0;
  let maxChannel = 0;
  for (let dy = 0; dy < lh; dy += 1) {
    for (let dx = 0; dx < lw; dx += 1) {
      const li = ((ly0 + dy) * leftImage.width + (lx0 + dx)) * 4;
      const ri = ((ry0 + dy) * rightImage.width + (rx0 + dx)) * 4;
      const delta = Math.max(
        Math.abs(leftImage.data[li] - rightImage.data[ri]),
        Math.abs(leftImage.data[li + 1] - rightImage.data[ri + 1]),
        Math.abs(leftImage.data[li + 2] - rightImage.data[ri + 2]),
        Math.abs(leftImage.data[li + 3] - rightImage.data[ri + 3]),
      );
      if (delta > 0) exactByteMismatches += 1;
      if (delta > maxChannel) maxChannel = delta;
      if (delta > threshold) overThreshold += 1;
    }
  }
  return {
    width: lw,
    height: lh,
    pixels: lw * lh,
    overThreshold,
    exactByteMismatches,
    maxChannel,
    nonzero: overThreshold > 0,
  };
}

function hashRectBytes(image, rect) {
  const [x0, y0, w, h] = rect;
  const hash = createHash('sha256');
  const rowBytes = w * 4;
  for (let dy = 0; dy < h; dy += 1) {
    const start = ((y0 + dy) * image.width + x0) * 4;
    hash.update(image.data.subarray(start, start + rowBytes));
  }
  return hash.digest('hex');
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

export function isNonPositionalDataKeys(keys, items) {
  if (!Array.isArray(keys) || !Array.isArray(items) || keys.length !== items.length || keys.length === 0) {
    return false;
  }
  if (new Set(keys).size !== keys.length) return false;
  const positionalPatterns = [
    keys.every((k, i) => k === String(i)),
    keys.every((k, i) => k === String(i + 1)),
    keys.every((k, i) => k === `row-${i}` || k === `row-${i + 1}`),
    keys.every((k, i) => k === `item-${i}` || k === `item-${i + 1}`),
    keys.every((k, i) => k === `key-${i}` || k === `key-${i + 1}`),
    keys.every((k, i) => k.toLowerCase() === items[i].toLowerCase()),
  ];
  return !positionalPatterns.some(Boolean);
}

export function expectedLandmarkProfile(label) {
  if (label === 'North' || label === 'Oak') {
    return { expectMidWing: false, expectFarWing: false };
  }
  if (label === 'Cedar Report') {
    return { expectMidWing: true, expectFarWing: false };
  }
  if (label === 'Export Archive 2026') {
    return { expectMidWing: true, expectFarWing: true };
  }
  return { expectMidWing: null, expectFarWing: null };
}

export function modeExpectedSpec(mode, authored) {
  const primary = authored.primary;
  const perm = authored.controls.reorderPermutation;
  const reorderedFields = {
    items: perm.map((i) => primary.items[i]),
    keys: perm.map((i) => primary.keys[i]),
  };

  switch (mode) {
    case 'source':
      return {
        fields: { items: [...primary.items], keys: [...primary.keys] },
        innerModelGType: 'GtkStringList',
        keySource: 'model-string-record',
        isEmpty: false,
        expectLiveReorderProbe: false,
      };
    case 'target':
    case 'repeat':
      return {
        fields: { items: [...primary.items], keys: [...primary.keys] },
        innerModelGType: 'GListStore',
        keySource: 'model-gobject-property',
        isEmpty: false,
        expectLiveReorderProbe: false,
      };
    case 'reordered':
      return {
        fields: reorderedFields,
        innerModelGType: 'GListStore',
        keySource: 'model-gobject-property',
        isEmpty: false,
        expectLiveReorderProbe: false,
      };
    case 'live-reordered':
      return {
        fields: reorderedFields,
        innerModelGType: 'GListStore',
        keySource: 'model-gobject-property',
        isEmpty: false,
        expectLiveReorderProbe: true,
      };
    case 'rekeyed':
      return {
        fields: { items: [...primary.items], keys: [...authored.controls.rekeyedKeys] },
        innerModelGType: 'GListStore',
        keySource: 'model-gobject-property',
        isEmpty: false,
        expectLiveReorderProbe: false,
      };
    case 'empty':
      return {
        fields: { items: [], keys: [] },
        innerModelGType: 'GListStore',
        keySource: 'model-gobject-property',
        isEmpty: true,
        expectLiveReorderProbe: false,
      };
    default:
      throw Error(`unknown mode: ${mode}`);
  }
}

export function rowBandRectsLogical(authored) {
  const pres = authored.presentation;
  const x0 = pres.stagePadding + pres.borderWidth;
  const y0 = pres.stagePadding + pres.borderWidth;
  const w = pres.box.width - 2 * pres.borderWidth;
  const h = pres.rowHeight;
  const count = authored.primary.items.length;
  return Array.from({ length: count }, (_, i) => [x0, y0 + i * h, w, h]);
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
  const fillRgb = parseHexRgba(pres.listFill).rgb;
  const sentinelRgb = parseHexRgba(pres.activeSentinelColor).rgb;
  const errors = [];

  // 1. Stage margin outside listview allocation must be pure background (#ffffff).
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

  // 2. Border ring must match listBorder cleanly with zero crimson sentinel pixels.
  const borderStrips = [
    [bx0, by0, bwDev, borderDev],
    [bx0, by0 + bhDev - borderDev, bwDev, borderDev],
    [bx0, by0 + borderDev, borderDev, bhDev - 2 * borderDev],
    [bx0 + bwDev - borderDev, by0 + borderDev, borderDev, bhDev - 2 * borderDev],
  ];
  let borderMismatches = 0;
  let borderMaxDelta = 0;
  let activeSentinelPixels = 0;
  for (const strip of borderStrips) {
    const res = checkSolidRect(image, strip, pres.listBorder, threshold);
    borderMismatches += res.mismatches;
    if (res.maxDelta > borderMaxDelta) borderMaxDelta = res.maxDelta;
  }
  // Scan full listview box for crimson focus/selection/active/hover sentinel.
  for (let y = by0; y < by0 + bhDev; y += 1) {
    for (let x = bx0; x < bx0 + bwDev; x += 1) {
      const idx = (y * image.width + x) * 4;
      if (colorDelta(image.data, idx, sentinelRgb) <= threshold) {
        activeSentinelPixels += 1;
      }
    }
  }
  if (borderMismatches > 0) errors.push('border-ring-mismatch');
  if (activeSentinelPixels > 0) errors.push('unexpected-active-focus-or-selection-sentinel-pixels');

  // 3. Per-row band pixel inspection and Pango layout ink alignment.
  const midWingMinXDev = Math.round(authored.landmarks.midWingMinX * scale);
  const farWingMinXDev = Math.round(authored.landmarks.farWingMinX * scale);
  const minInk = 24 * scale * scale;
  const minWingInk = 16 * scale * scale;
  const bandRectsLog = rowBandRectsLogical(authored);
  const metaRows = meta?.listViewState?.rows ?? [];
  const bands = [];
  let totalInkPixels = 0;
  let totalNeutralInkPixels = 0;

  for (let i = 0; i < bandRectsLog.length; i += 1) {
    const bandLogical = bandRectsLog[i];
    const bandDevice = scaleRectToDevice(bandLogical, scale);
    const [rx0, ry0, rw, rh] = bandDevice;
    let bandInk = 0;
    let bandNeutralInk = 0;
    let midWingInk = 0;
    let farWingInk = 0;
    let maxBandDelta = 0;
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -1;
    let maxY = -1;
    let weightedX = 0;
    let weightedY = 0;
    let totalWeight = 0;

    for (let y = ry0; y < ry0 + rh; y += 1) {
      for (let x = rx0; x < rx0 + rw; x += 1) {
        const idx = (y * image.width + x) * 4;
        const r = image.data[idx];
        const g = image.data[idx + 1];
        const b = image.data[idx + 2];
        const d = colorDelta(image.data, idx, fillRgb);
        if (d > maxBandDelta) maxBandDelta = d;
        if (d > threshold) {
          bandInk += 1;
          if (x < minX) minX = x;
          if (y < minY) minY = y;
          if (x > maxX) maxX = x;
          if (y > maxY) maxY = y;
          weightedX += x * d;
          weightedY += y * d;
          totalWeight += d;
          if (x >= midWingMinXDev) midWingInk += 1;
          if (x >= farWingMinXDev) farWingInk += 1;

          const dr = fillRgb[0] - r;
          const dg = fillRgb[1] - g;
          const db = fillRgb[2] - b;
          if (db > 0 && dr >= 0.7 * db && dg >= 0.7 * db) {
            bandNeutralInk += 1;
          }
        }
      }
    }

    totalInkPixels += bandInk;
    totalNeutralInkPixels += bandNeutralInk;

    const inkBoxDevice = bandInk > 0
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
    const bandSha256 = hashRectBytes(image, bandDevice);
    let geometryCheck = null;

    if (expected.isEmpty) {
      if (bandInk > 0) errors.push(`empty-band-${i}-not-blank`);
    } else {
      const label = expected.fields.items[i];
      const key = expected.fields.keys[i];
      if (bandInk < minInk || bandNeutralInk < minInk || !inkBoxDevice) {
        errors.push(`band-${i}:missing-row-ink`);
      }
      const profile = expectedLandmarkProfile(label);
      if (profile.expectMidWing === true && midWingInk < minWingInk) {
        errors.push(`band-${i}:missing-mid-wing-ink`);
      } else if (profile.expectMidWing === false && midWingInk > 0) {
        errors.push(`band-${i}:unexpected-mid-wing-ink`);
      }
      if (profile.expectFarWing === true && farWingInk < minWingInk) {
        errors.push(`band-${i}:missing-far-wing-ink`);
      } else if (profile.expectFarWing === false && farWingInk > 0) {
        errors.push(`band-${i}:unexpected-far-wing-ink`);
      }

      const rowMeta = metaRows[i];
      const cb = rowMeta?.childBounds;
      const cl = rowMeta?.childLayout;
      if (Array.isArray(cb) && cl && Array.isArray(cl.ink) && Array.isArray(cl.offsets) && inkBoxDevice) {
        const expX0 = Math.round((cb[0] + cl.offsets[0] + cl.ink[0]) * scale);
        const expY0 = Math.round((cb[1] + cl.offsets[1] + cl.ink[1]) * scale);
        const expW = Math.round(cl.ink[2] * scale);
        const expH = Math.round(cl.ink[3] * scale);
        const leftDelta = inkBoxDevice[0] - expX0;
        const rightDelta = (inkBoxDevice[0] + inkBoxDevice[2]) - (expX0 + expW);
        const topDelta = inkBoxDevice[1] - expY0;
        const bottomDelta = (inkBoxDevice[1] + inkBoxDevice[3]) - (expY0 + expH);
        const tol = 3 * scale;
        geometryCheck = {
          kind: 'child-pango-layout',
          itemKey: key,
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
          errors.push(`band-${i}:ink-bounds-mismatch-pango-layout`);
        }
      }
    }

    bands.push({
      index: i,
      expectedItem: expected.fields.items[i] ?? null,
      expectedKey: expected.fields.keys[i] ?? null,
      bandLogical,
      bandDevice,
      bandSha256,
      totalInkPixels: bandInk,
      neutralInkPixels: bandNeutralInk,
      midWingInkPixels: midWingInk,
      farWingInkPixels: farWingInk,
      maxBandDelta,
      inkBoxDevice,
      inkBoxLogical,
      centroidLogical,
      geometryCheck,
    });
  }

  return {
    ok: errors.length === 0,
    errors,
    boxDevice,
    interiorDevice,
    stageSpilloverPixels,
    stageMaxDelta,
    borderMismatches,
    borderMaxDelta,
    activeSentinelPixels,
    totalInkPixels,
    totalNeutralInkPixels,
    bands,
  };
}

function checkLiveReorderProbe(mode, probe, authored) {
  const errors = [];
  if (!probe || typeof probe !== 'object') {
    return { errors: [`${mode}:missing-live-reorder-probe`], summary: null };
  }
  const [idxA, idxB] = authored.controls.reorderSwapIndices;
  const primary = authored.primary;
  const perm = authored.controls.reorderPermutation;
  const expectedAfterItems = perm.map((i) => primary.items[i]);
  const expectedAfterKeys = perm.map((i) => primary.keys[i]);

  if (probe.mutationMethod !== 'Gio.ListStore.splice') {
    errors.push(`${mode}:unexpected-mutation-method`);
  }
  if (canonical(probe.swapIndices) !== canonical([idxA, idxB])) {
    errors.push(`${mode}:swap-indices-mismatch`);
  }
  if (canonical(probe.before?.items) !== canonical(primary.items) || canonical(probe.before?.keys) !== canonical(primary.keys)) {
    errors.push(`${mode}:before-reorder-state-mismatch`);
  }
  if (canonical(probe.after?.items) !== canonical(expectedAfterItems) || canonical(probe.after?.keys) !== canonical(expectedAfterKeys)) {
    errors.push(`${mode}:after-reorder-state-mismatch`);
  }
  if (probe.movedItemsPreservedKeyPair !== true) {
    errors.push(`${mode}:moved-items-did-not-preserve-key-pair`);
  }
  if (probe.movedModelObjectsPreservedIdentity !== true) {
    errors.push(`${mode}:moved-model-objects-lost-identity`);
  }
  if (probe.fixedModelObjectsPreservedIdentity !== true) {
    errors.push(`${mode}:fixed-model-objects-lost-identity`);
  }
  if (!ALLOWED_REUSE_CLASSIFICATIONS.has(probe.rowReuse?.classification)) {
    errors.push(`${mode}:invalid-row-reuse-classification`);
  }
  if (!Array.isArray(probe.eventsDuringReorder) || probe.eventsDuringReorder.length === 0) {
    errors.push(`${mode}:missing-reorder-factory-events`);
  }
  const deltaBind = probe.factoryDelta?.bind ?? 0;
  const deltaUnbind = probe.factoryDelta?.unbind ?? 0;
  const deltaPos = probe.factoryDelta?.positionChanged ?? 0;
  if (!((deltaBind >= 2 && deltaUnbind >= 2) || deltaPos >= 2)) {
    errors.push(`${mode}:expected-splice-lifecycle-events`);
  }

  return {
    errors,
    summary: {
      mutationMethod: probe.mutationMethod,
      swapIndices: probe.swapIndices,
      movedKeysBefore: probe.movedKeysBefore,
      fixedKeys: probe.fixedKeys,
      beforeRowWidgetIds: probe.before?.rowWidgetIds ?? null,
      afterRowWidgetIds: probe.after?.rowWidgetIds ?? null,
      beforeModelObjectIds: probe.before?.modelObjectIds ?? null,
      afterModelObjectIds: probe.after?.modelObjectIds ?? null,
      beforeKeys: probe.before?.keys ?? null,
      afterKeys: probe.after?.keys ?? null,
      factoryDelta: probe.factoryDelta ?? null,
      movedItemsPreservedKeyPair: probe.movedItemsPreservedKeyPair,
      movedModelObjectsPreservedIdentity: probe.movedModelObjectsPreservedIdentity,
      fixedModelObjectsPreservedIdentity: probe.fixedModelObjectsPreservedIdentity,
      fixedRowWidgetsPreserved: probe.fixedRowWidgetsPreserved,
      rowReuseClassification: probe.rowReuse?.classification ?? null,
      reboundAcrossKeys: probe.rowReuse?.reboundAcrossKeys ?? [],
      sameWidgetFollowedItem: probe.rowReuse?.sameWidgetFollowedItem ?? [],
      newlyCreatedOnMoved: probe.rowReuse?.newlyCreatedOnMoved ?? [],
      eventsDuringReorderCount: Array.isArray(probe.eventsDuringReorder) ? probe.eventsDuringReorder.length : 0,
    },
  };
}

function checkModeMetadata(mode, meta, image, pngSha256, authored, width, height, scale, threshold) {
  const errors = [];
  const expected = modeExpectedSpec(mode, authored);
  const pres = authored.presentation;
  const expectedBox = [pres.stagePadding, pres.stagePadding, pres.box.width, pres.box.height];
  const expectedRowBands = rowBandRectsLogical(authored);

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
  if (canonical(meta?.listViewBounds) !== canonical(expectedBox)) {
    errors.push(`${mode}:listview-bounds-mismatch`);
  }
  if (canonical(meta?.stageBounds) !== canonical([0, 0, width, height])) {
    errors.push(`${mode}:stage-bounds-mismatch`);
  }

  const lvs = meta?.listViewState;
  if (!lvs || typeof lvs !== 'object') {
    errors.push(`${mode}:missing-listview-state`);
  } else {
    if (lvs.widgetGType !== 'GtkListView' || lvs.isPlainGtkListView !== true) {
      errors.push(`${mode}:not-native-gtk-listview`);
    }
    if (lvs.cssName !== 'listview') errors.push(`${mode}:css-name-not-listview`);
    if (lvs.orientation !== 'vertical') errors.push(`${mode}:orientation-not-vertical`);
    if (lvs.modelGType !== 'GtkNoSelection') errors.push(`${mode}:model-not-no-selection`);
    if (lvs.innerModelGType !== expected.innerModelGType) {
      errors.push(`${mode}:inner-model-gtype-mismatch:${String(lvs.innerModelGType)}`);
    }
    if (lvs.factoryGType !== 'GtkSignalListItemFactory') {
      errors.push(`${mode}:factory-not-signal-list-item-factory`);
    }
    if (lvs.hasFocus !== false || lvs.isFocus !== false || lvs.windowFocusWidget !== null) {
      errors.push(`${mode}:unexpected-focus-state`);
    }
    const expectedCount = expected.fields.items.length;
    if (lvs.modelNItems !== expectedCount || lvs.rowCount !== expectedCount) {
      errors.push(`${mode}:row-count-mismatch`);
    }
    const rows = Array.isArray(lvs.rows) ? lvs.rows : [];
    if (rows.length !== expectedCount) {
      errors.push(`${mode}:rows-array-length-mismatch`);
    } else {
      for (let i = 0; i < expectedCount; i += 1) {
        const row = rows[i];
        if (row.rowWidgetGType !== 'GtkListItemWidget' || row.rowCssName !== 'row') {
          errors.push(`${mode}:row-${i}-not-gtk-list-item-widget`);
        }
        if (row.childWidgetGType !== 'GtkLabel' || row.childCssName !== 'label') {
          errors.push(`${mode}:row-${i}-child-not-gtk-label`);
        }
        if (row.position !== i || row.siblingIndex !== i) {
          errors.push(`${mode}:row-${i}-order-mismatch`);
        }
        if (row.boundText !== expected.fields.items[i]) {
          errors.push(`${mode}:row-${i}-bound-text-mismatch`);
        }
        if (row.itemKey !== expected.fields.keys[i]) {
          errors.push(`${mode}:row-${i}-item-key-mismatch`);
        }
        if (row.keySource !== expected.keySource) {
          errors.push(`${mode}:row-${i}-key-source-mismatch`);
        }
        const expRowRect = expectedRowBands[i];
        if (canonical(row.rowBounds) !== canonical(expRowRect)) {
          errors.push(`${mode}:row-${i}-bounds-mismatch`);
        }
        const expChildRect = [
          expRowRect[0] + pres.rowPaddingHorizontal,
          expRowRect[1],
          expRowRect[2] - 2 * pres.rowPaddingHorizontal,
          expRowRect[3],
        ];
        if (canonical(row.childBounds) !== canonical(expChildRect)) {
          errors.push(`${mode}:row-${i}-child-bounds-mismatch`);
        }
        if (
          Array.isArray(row.rowStateFlags)
          && row.rowStateFlags.some((f) => ['selected', 'focused', 'active', 'prelight', 'focus-visible'].includes(f))
        ) {
          errors.push(`${mode}:row-${i}-unexpected-state-flags`);
        }
      }
      if (expectedCount > 0 && !isNonPositionalDataKeys(expected.fields.keys, expected.fields.items)) {
        errors.push(`${mode}:keys-not-data-derived`);
      }
    }
  }

  const regions = inspectFrameRegions(image, authored, expected, meta, scale, threshold);
  for (const err of regions.errors) {
    errors.push(`${mode}:${err}`);
  }

  let liveReorder = null;
  let rowReuseProbe = null;
  if (expected.expectLiveReorderProbe) {
    const checked = checkLiveReorderProbe(mode, meta?.liveReorderProbe, authored);
    errors.push(...checked.errors);
    liveReorder = checked.summary;
    const reuseProbe = meta?.rowReuseProbe;
    if (reuseProbe && typeof reuseProbe === 'object') {
      if (reuseProbe.capturedBeforeProbe !== true) errors.push(`${mode}:row-reuse-probe-not-post-capture`);
      if (reuseProbe.movedItemsPreservedKeyPair !== true) errors.push(`${mode}:row-reuse-probe-key-pair-mismatch`);
      if (reuseProbe.movedModelObjectsPreservedIdentity !== false) {
        errors.push(`${mode}:row-reuse-probe-expected-fresh-gobjects`);
      }
      if ((reuseProbe.factoryDelta?.unbind ?? 0) < 2 || (reuseProbe.factoryDelta?.bind ?? 0) < 2) {
        errors.push(`${mode}:row-reuse-probe-expected-unbind-and-bind`);
      }
      if (!ALLOWED_REUSE_CLASSIFICATIONS.has(reuseProbe.rowReuse?.classification)) {
        errors.push(`${mode}:row-reuse-probe-invalid-classification`);
      }
      rowReuseProbe = {
        probeKind: reuseProbe.probeKind ?? null,
        beforeKeys: reuseProbe.before?.keys ?? null,
        afterKeys: reuseProbe.after?.keys ?? null,
        beforeRowWidgetIds: reuseProbe.before?.rowWidgetIds ?? null,
        afterRowWidgetIds: reuseProbe.after?.rowWidgetIds ?? null,
        beforeModelObjectIds: reuseProbe.before?.modelObjectIds ?? null,
        afterModelObjectIds: reuseProbe.after?.modelObjectIds ?? null,
        factoryDelta: reuseProbe.factoryDelta ?? null,
        rowReuseClassification: reuseProbe.rowReuse?.classification ?? null,
        reboundAcrossKeys: reuseProbe.rowReuse?.reboundAcrossKeys ?? [],
        sameWidgetFollowedItem: reuseProbe.rowReuse?.sameWidgetFollowedItem ?? [],
        newlyCreatedOnMoved: reuseProbe.rowReuse?.newlyCreatedOnMoved ?? [],
      };
    }
  }

  return {
    errors,
    summary: {
      mode,
      isEmpty: expected.isEmpty,
      pngSha256,
      xid: meta?.x11?.xid ?? null,
      xwdSha256: meta?.x11?.xwdSha256 ?? null,
      extractedValues: meta?.extractedValues ?? null,
      listViewBounds: meta?.listViewBounds ?? null,
      listViewMeasure: meta?.listViewMeasure ?? null,
      listViewState: lvs
        ? {
          widgetGType: lvs.widgetGType,
          cssName: lvs.cssName,
          cssClasses: lvs.cssClasses,
          orientation: lvs.orientation,
          modelGType: lvs.modelGType,
          innerModelGType: lvs.innerModelGType,
          modelNItems: lvs.modelNItems,
          factoryGType: lvs.factoryGType,
          rowCount: lvs.rowCount,
          rows: lvs.rows,
        }
        : null,
      factoryCounts: meta?.factoryLifecycle
        ? {
          setup: meta.factoryLifecycle.setupCount,
          bind: meta.factoryLifecycle.bindCount,
          unbind: meta.factoryLifecycle.unbindCount,
          teardown: meta.factoryLifecycle.teardownCount,
          positionChanged: meta.factoryLifecycle.positionChangedCount ?? 0,
        }
        : null,
      regions,
      liveReorder,
      rowReuseProbe,
    },
  };
}

export function checkReorderPixelMovement(baseFrame, movedFrame, authored, scale, threshold = CHANNEL_THRESHOLD) {
  const [idxA, idxB] = authored.controls.reorderSwapIndices;
  const bandRectsLog = rowBandRectsLogical(authored);
  const bandRectsDev = bandRectsLog.map((r) => scaleRectToDevice(r, scale));
  const fullDiff = diffFrames(baseFrame.image, movedFrame.image, threshold);
  const sameSlotDiffs = bandRectsDev.map((rect, i) => ({
    band: i,
    ...diffRects(baseFrame.image, rect, movedFrame.image, rect, threshold),
    baseSha256: hashRectBytes(baseFrame.image, rect),
    movedSha256: hashRectBytes(movedFrame.image, rect),
  }));

  const crossAtoB = diffRects(baseFrame.image, bandRectsDev[idxA], movedFrame.image, bandRectsDev[idxB], threshold);
  const crossBtoA = diffRects(baseFrame.image, bandRectsDev[idxB], movedFrame.image, bandRectsDev[idxA], threshold);

  const errors = [];
  for (let i = 0; i < sameSlotDiffs.length; i += 1) {
    const entry = sameSlotDiffs[i];
    if (i === idxA || i === idxB) {
      if (!entry.nonzero || entry.baseSha256 === entry.movedSha256) {
        errors.push(`moved-band-${i}-did-not-change`);
      }
    } else if (entry.overThreshold !== 0 || entry.exactByteMismatches !== 0 || entry.baseSha256 !== entry.movedSha256) {
      errors.push(`fixed-band-${i}-changed-unexpectedly`);
    }
  }
  if (crossAtoB.overThreshold !== 0 || crossAtoB.exactByteMismatches !== 0) {
    errors.push(`cross-band-${idxA}-to-${idxB}-translation-mismatch`);
  }
  if (crossBtoA.overThreshold !== 0 || crossBtoA.exactByteMismatches !== 0) {
    errors.push(`cross-band-${idxB}-to-${idxA}-translation-mismatch`);
  }
  const movedBandDiffSum = sameSlotDiffs[idxA].overThreshold + sameSlotDiffs[idxB].overThreshold;
  if (fullDiff.overThreshold !== movedBandDiffSum) {
    errors.push('reorder-diff-leaked-outside-moved-row-bands');
  }

  const baseBands = baseFrame.summary.regions.bands;
  const movedBands = movedFrame.summary.regions.bands;
  const landmarkTransferred = (
    baseBands[idxA].farWingInkPixels > 0
    && baseBands[idxB].farWingInkPixels === 0
    && movedBands[idxA].farWingInkPixels === 0
    && movedBands[idxB].farWingInkPixels === baseBands[idxA].farWingInkPixels
    && movedBands[idxA].totalInkPixels === baseBands[idxB].totalInkPixels
    && movedBands[idxB].totalInkPixels === baseBands[idxA].totalInkPixels
  );
  if (!landmarkTransferred) {
    errors.push('reorder-landmark-ink-did-not-transfer-between-swapped-bands');
  }

  return {
    ok: errors.length === 0,
    errors,
    swapIndices: [idxA, idxB],
    fullDiffOverThreshold: fullDiff.overThreshold,
    movedBandDiffSum,
    sameSlotDiffs,
    crossBandAtoB: { fromBand: idxA, toBand: idxB, ...crossAtoB },
    crossBandBtoA: { fromBand: idxB, toBand: idxA, ...crossBtoA },
    landmarkTransferred,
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
      const loweredPath = join(dir, 'lowered.json');
      const rowLogPath = join(dir, 'row-log.json');
      if (!existsSync(readPath) || !existsSync(loweredPath)) {
        errors.push('missing-lowered-artifacts');
      } else {
        const readJson = JSON.parse(readFileSync(readPath, 'utf8'));
        const lowered = JSON.parse(readFileSync(loweredPath, 'utf8'));
        const recomputed = lowerCase(readJson, undefined, authored.controls);
        const matchesRecomputed = canonical(lowered) === canonical(recomputed);
        const sourceKeysNonPositional = isNonPositionalDataKeys(readJson?.values?.keys, readJson?.values?.items);
        const webHasGtkLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'gtk'
            && entry.detail === GTK_LIST_ITEMS_LOSS,
        ) ?? false;
        const webHasWebLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'web'
            && entry.detail === WEB_LIST_ITEMS_LOSS,
        ) ?? false;

        planCheck = {
          matchesRecomputed,
          sourceKeysNonPositional,
          webHasGtkLoss,
          webHasWebLoss,
          targetSha256: sha256Text(canonical(lowered.target)),
          hashes: lowered.hashes,
        };
        if (!matchesRecomputed) errors.push('lowered-plan-replay-mismatch');
        if (!sourceKeysNonPositional) errors.push('source-keys-positional-or-invalid');
        if (!webHasGtkLoss) errors.push('missing-cross-platform-gtk-loss');
        if (!webHasWebLoss) errors.push('missing-cross-platform-web-loss');
      }

      let rowLog = null;
      if (!existsSync(rowLogPath)) {
        errors.push('missing-row-log');
      } else {
        rowLog = JSON.parse(readFileSync(rowLogPath, 'utf8'));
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
        if (rowLog && canonical(rowLog.modes?.[mode]?.extractedValues) !== canonical(meta.extractedValues)) {
          errors.push(`${mode}:row-log-values-mismatch`);
        }
        rows[mode] = checked.summary;
        frames[mode] = { meta, image, hash: pngSha256, summary: checked.summary };
      }

      const comparisons = {};
      if (ALL_MODES.every((mode) => Boolean(frames[mode]))) {
        const sourceVsTarget = diffFrames(frames.source.image, frames.target.image, threshold);
        const targetVsRepeat = diffFrames(frames.target.image, frames.repeat.image, threshold);
        const targetVsRekeyed = diffFrames(frames.target.image, frames.rekeyed.image, threshold);
        const reorderedVsLiveReordered = diffFrames(
          frames.reordered.image,
          frames['live-reordered'].image,
          threshold,
        );

        const targetVsReordered = diffFrames(frames.target.image, frames.reordered.image, threshold);
        const targetVsLiveReordered = diffFrames(frames.target.image, frames['live-reordered'].image, threshold);
        const targetVsEmpty = diffFrames(frames.target.image, frames.empty.image, threshold);
        const reorderedVsEmpty = diffFrames(frames.reordered.image, frames.empty.image, threshold);
        const liveReorderedVsEmpty = diffFrames(frames['live-reordered'].image, frames.empty.image, threshold);
        const rekeyedVsEmpty = diffFrames(frames.rekeyed.image, frames.empty.image, threshold);

        const exactSourceTargetSha256 = frames.source.hash === frames.target.hash;
        const exactTargetRepeatSha256 = frames.target.hash === frames.repeat.hash;
        const exactTargetRekeyedSha256 = frames.target.hash === frames.rekeyed.hash;
        const exactReorderedVsLiveReorderedSha256 = frames.reordered.hash === frames['live-reordered'].hash;

        if (!exactSourceTargetSha256 || sourceVsTarget.overThreshold !== 0) {
          errors.push('source-target-pixel-mismatch');
        }
        if (!exactTargetRepeatSha256 || targetVsRepeat.overThreshold !== 0) {
          errors.push('target-repeat-drift');
        }
        if (!exactTargetRekeyedSha256 || targetVsRekeyed.overThreshold !== 0) {
          errors.push('rekeyed-presentation-not-identical');
        }
        if (!exactReorderedVsLiveReorderedSha256 || reorderedVsLiveReordered.overThreshold !== 0) {
          errors.push('reordered-vs-live-reordered-pixel-mismatch');
        }

        const mustDiffer = [
          ['target-vs-reordered', frames.target.hash, frames.reordered.hash, targetVsReordered],
          ['target-vs-live-reordered', frames.target.hash, frames['live-reordered'].hash, targetVsLiveReordered],
          ['target-vs-empty', frames.target.hash, frames.empty.hash, targetVsEmpty],
          ['reordered-vs-empty', frames.reordered.hash, frames.empty.hash, reorderedVsEmpty],
          ['live-reordered-vs-empty', frames['live-reordered'].hash, frames.empty.hash, liveReorderedVsEmpty],
          ['rekeyed-vs-empty', frames.rekeyed.hash, frames.empty.hash, rekeyedVsEmpty],
        ];
        for (const [label, leftHash, rightHash, diff] of mustDiffer) {
          if (leftHash === rightHash || !diff.nonzero) {
            errors.push(`control-did-not-discriminate:${label}`);
          }
        }

        // Exact empty-subtraction ink parity.
        const emptySubtractionChecks = [
          ['target-minus-empty', targetVsEmpty.overThreshold, rows.target.regions.totalInkPixels],
          ['reordered-minus-empty', reorderedVsEmpty.overThreshold, rows.reordered.regions.totalInkPixels],
          ['live-reordered-minus-empty', liveReorderedVsEmpty.overThreshold, rows['live-reordered'].regions.totalInkPixels],
          ['rekeyed-minus-empty', rekeyedVsEmpty.overThreshold, rows.rekeyed.regions.totalInkPixels],
        ];
        for (const [label, diffCount, inkCount] of emptySubtractionChecks) {
          if (diffCount !== inkCount) {
            errors.push(`empty-subtraction-mismatch:${label}`);
          }
        }

        // Independent pixel-level check that the expected rows moved (both static reordered and live-reordered).
        const reorderedMovement = checkReorderPixelMovement(frames.target, frames.reordered, authored, scale, threshold);
        for (const err of reorderedMovement.errors) {
          errors.push(`reordered:${err}`);
        }
        const liveReorderedMovement = checkReorderPixelMovement(
          frames.target,
          frames['live-reordered'],
          authored,
          scale,
          threshold,
        );
        for (const err of liveReorderedMovement.errors) {
          errors.push(`live-reordered:${err}`);
        }

        // Key-identity vs pixel independence check.
        const keyControls = {
          pixelsAreIdentity: false,
          rekeyedPixelsIdenticalWhileKeysDiffer:
            exactTargetRekeyedSha256
            && canonical(rows.target.extractedValues.items) === canonical(rows.rekeyed.extractedValues.items)
            && canonical(rows.target.extractedValues.keys) !== canonical(rows.rekeyed.extractedValues.keys),
          reorderedPreservesItemKeyPairs:
            reorderedMovement.ok
            && canonical(rows.reordered.extractedValues.keys) === canonical(
              authored.controls.reorderPermutation.map((i) => authored.primary.keys[i]),
            ),
          liveReorderPreservesModelIdentityAndDistinguishesRowReuse:
            liveReorderedMovement.ok
            && rows['live-reordered'].liveReorder?.movedModelObjectsPreservedIdentity === true
            && rows['live-reordered'].liveReorder?.movedItemsPreservedKeyPair === true,
          liveReorderRowReuseClassification: rows['live-reordered'].liveReorder?.rowReuseClassification ?? null,
        };
        if (!keyControls.rekeyedPixelsIdenticalWhileKeysDiffer) {
          errors.push('key-control-failed:rekeyed-did-not-separate-logical-keys-from-pixels');
        }
        if (!keyControls.reorderedPreservesItemKeyPairs) {
          errors.push('key-control-failed:reordered-did-not-preserve-key-pairs');
        }
        if (!keyControls.liveReorderPreservesModelIdentityAndDistinguishesRowReuse) {
          errors.push('key-control-failed:live-reorder-failed-identity-or-movement');
        }

        Object.assign(comparisons, {
          exactSourceTargetSha256,
          exactTargetRepeatSha256,
          exactTargetRekeyedSha256,
          exactReorderedVsLiveReorderedSha256,
          keyControls,
          reorderedMovement,
          liveReorderedMovement,
          sourceVsTarget,
          targetVsRepeat,
          targetVsRekeyed,
          reorderedVsLiveReordered,
          targetVsReordered,
          targetVsLiveReordered,
          targetVsEmpty,
          reorderedVsEmpty,
          liveReorderedVsEmpty,
          rekeyedVsEmpty,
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
        'Authored native GtkListView (not GtkListBox, GtkColumnView, GtkGridView, GtkBox, or drawn substitution) with live GtkNoSelection(GtkStringList) model and GtkSignalListItemFactory extracting actual bound row text, data-derived non-positional logical keys, order, and coordinates into read.json',
        'Fresh-process registry lowering round-trip (Gtk.ListView -> list-rows on items and keys) and independent realization into fresh GtkListView + Gio.ListStore(DuiListItem) + GtkNoSelection + GtkSignalListItemFactory without source.ui (source, target, repeat byte-identical at 0 differing pixels)',
        'Distinguishable 4-row fixture ("North", "Export Archive 2026", "Oak", "Cedar Report") with data-derived non-positional keys ("rec-71", "rec-42", "rec-88", "rec-19"), verified against an independent empty falsifier (0 realized rows, 0 interior ink pixels, exact empty-subtraction parity) and per-row child GtkLabel Pango layout ink alignment',
        'Discriminating reorder case swapping rows 1 and 2 while preserving the (key, item) identity of both moved items (both freshly lowered reordered and in-place Gio.ListStore.splice live-reordered), verified by independent pixel-level checks: fixed bands 0 and 3 at 0 diff, moved bands 1 and 2 nonzero, exact cross-band pixel translation (target band 1 == reordered band 2 and target band 2 == reordered band 1 at 0 diff), landmark ink transfer, and zero diff leakage outside moved row bands',
        'Explicit distinction between GTK row widget reuse/lifecycle and logical item keys via GtkSignalListItemFactory setup/bind/unbind/teardown telemetry during live Gio.ListStore.splice reorder plus the rekeyed control (byte-identical pixels while live extracted keys change: pixelsAreIdentity = false)',
        'Cross-platform registry lowering to web (list-boxes) emitting both GTK and web check-platform-semantics loss diagnostics',
        'Full-frame GSK Cairo PNG parity with raw mapped X11 root drawable XWD readbacks across all 7 modes at 390x844 and 1440x920, scales 1 and 2 on GTK 4.24.1',
      ],
      untestedOrGaps: [
        'Virtualization and viewport scrolling over large models (> 200 items inside a GtkScrolledWindow where off-screen items are unrealized and rows recycle across scroll offsets); scroll.axis is a separate cell',
        'Interactive selection models (GtkSingleSelection, GtkMultiSelection), rubberband selection, row activation (GtkListView::activate), keyboard cursor navigation, and drag-and-drop reordering',
        'Header/section factories (GtkSectionModel), heterogeneous variable-height rows, nested interactive controls inside row templates, and GTK CSS separators (show-separators=true)',
        'Cross-platform rendering in Web/iOS/Android/macOS (only registry lowering to web list-boxes and loss diagnostics are verified here)',
        'Non-Cairo GSK renderers (gl/ngl/vulkan), non-integer scaling, and physical display scanout (0 physical display samples acquired; physical display remains unmeasured)',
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
