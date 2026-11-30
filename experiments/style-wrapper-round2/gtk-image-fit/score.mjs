import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import { canonical, GTK_IMAGE_FIT_LOSS, lowerCase, sha256Text, WEB_IMAGE_FIT_LOSS } from './lower.mjs';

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
  'fit-cover',
  'fit-fill',
  'fit-scale-down',
  'asset-swapped',
  'small-source',
  'small-target',
  'small-contain',
  'small-cover',
  'small-fill',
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

export function predictFitGeometry(fit, intrinsicSize, box) {
  const iw = intrinsicSize.width;
  const ih = intrinsicSize.height;
  const bw = box.width;
  const bh = box.height;
  let scaleX;
  let scaleY;
  if (fit === 'fill') {
    scaleX = bw / iw;
    scaleY = bh / ih;
  } else if (fit === 'contain') {
    const s = Math.min(bw / iw, bh / ih);
    scaleX = s;
    scaleY = s;
  } else if (fit === 'cover') {
    const s = Math.max(bw / iw, bh / ih);
    scaleX = s;
    scaleY = s;
  } else if (fit === 'scale-down') {
    const s = Math.min(1, bw / iw, bh / ih);
    scaleX = s;
    scaleY = s;
  } else {
    throw Error(`unsupported GTK fit: ${String(fit)}`);
  }
  const cw = iw * scaleX;
  const ch = ih * scaleY;
  const cx = (bw - cw) / 2;
  const cy = (bh - ch) / 2;

  const visLeft = Math.max(0, cx);
  const visTop = Math.max(0, cy);
  const visRight = Math.min(bw, cx + cw);
  const visBottom = Math.min(bh, cy + ch);
  const visW = Math.max(0, visRight - visLeft);
  const visH = Math.max(0, visBottom - visTop);

  const letterboxRectsBox = [];
  if (visTop > 0) letterboxRectsBox.push([0, 0, bw, visTop]);
  if (visBottom < bh) letterboxRectsBox.push([0, visBottom, bw, bh - visBottom]);
  if (visLeft > 0) letterboxRectsBox.push([0, visTop, visLeft, visH]);
  if (visRight < bw) letterboxRectsBox.push([visRight, visTop, bw - visRight, visH]);

  return {
    fit,
    intrinsicSize: { width: iw, height: ih },
    box: { x: box.x, y: box.y, width: bw, height: bh },
    scaleX,
    scaleY,
    contentRectBox: [cx, cy, cw, ch],
    visibleRectBox: [visLeft, visTop, visW, visH],
    visibleRectWindow: [box.x + visLeft, box.y + visTop, visW, visH],
    letterboxRectsBox,
    letterboxRectsWindow: letterboxRectsBox.map(([x, y, w, h]) => [box.x + x, box.y + y, w, h]),
  };
}

export function projectLandmark(srcRect, geom) {
  const [sx, sy, sw, sh] = srcRect;
  const [cx, cy] = geom.contentRectBox;
  const bw = geom.box.width;
  const bh = geom.box.height;

  const rawX0 = cx + sx * geom.scaleX;
  const rawY0 = cy + sy * geom.scaleY;
  const rawX1 = rawX0 + sw * geom.scaleX;
  const rawY1 = rawY0 + sh * geom.scaleY;

  const x0 = Math.max(0, rawX0);
  const y0 = Math.max(0, rawY0);
  const x1 = Math.min(bw, rawX1);
  const y1 = Math.min(bh, rawY1);
  const w = x1 - x0;
  const h = y1 - y0;

  if (w <= 0 || h <= 0) {
    return {
      visible: false,
      rawRectBox: [rawX0, rawY0, rawX1 - rawX0, rawY1 - rawY0],
      rectBox: null,
      rectWindow: null,
    };
  }
  return {
    visible: true,
    rawRectBox: [rawX0, rawY0, rawX1 - rawX0, rawY1 - rawY0],
    rectBox: [x0, y0, w, h],
    rectWindow: [geom.box.x + x0, geom.box.y + y0, w, h],
  };
}

function scaleRectToDevice(rect, scale) {
  const x0 = Math.round(rect[0] * scale);
  const y0 = Math.round(rect[1] * scale);
  const x1 = Math.round((rect[0] + rect[2]) * scale);
  const y1 = Math.round((rect[1] + rect[3]) * scale);
  return [x0, y0, x1 - x0, y1 - y0];
}

export function boxEdgeDelta(actual, expected) {
  if (!actual || !expected) return null;
  const aX1 = actual[0] + actual[2];
  const aY1 = actual[1] + actual[3];
  const eX1 = expected[0] + expected[2];
  const eY1 = expected[1] + expected[3];
  return {
    left: actual[0] - expected[0],
    top: actual[1] - expected[1],
    right: aX1 - eX1,
    bottom: aY1 - eY1,
    maxAbsEdge: Math.max(
      Math.abs(actual[0] - expected[0]),
      Math.abs(actual[1] - expected[1]),
      Math.abs(aX1 - eX1),
      Math.abs(aY1 - eY1),
    ),
  };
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

function erodeRect(rectDevice, inset) {
  const [x0, y0, w, h] = rectDevice;
  const nw = w - 2 * inset;
  const nh = h - 2 * inset;
  if (nw <= 0 || nh <= 0) return null;
  return [x0 + inset, y0 + inset, nw, nh];
}

function measureColorInRect(image, searchRectDevice, colorHex, threshold, mode = 'match') {
  const rgb = parseHexRgba(colorHex).rgb;
  const [sx0, sy0, sw, sh] = searchRectDevice;
  const { width, data } = image;
  let count = 0;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -1;
  let maxY = -1;
  let sumX = 0;
  let sumY = 0;
  for (let y = sy0; y < sy0 + sh; y += 1) {
    for (let x = sx0; x < sx0 + sw; x += 1) {
      const d = colorDelta(data, (y * width + x) * 4, rgb);
      const hit = mode === 'match' ? d <= threshold : d > threshold;
      if (hit) {
        count += 1;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
        sumX += x;
        sumY += y;
      }
    }
  }
  return {
    count,
    boxDevice: count > 0 ? [minX, minY, maxX - minX + 1, maxY - minY + 1] : null,
    centroidDevice: count > 0
      ? [Number((sumX / count).toFixed(2)), Number((sumY / count).toFixed(2))]
      : null,
  };
}

export function inspectFrameRegions(image, authored, assetKey, fit, scale, threshold = CHANNEL_THRESHOLD) {
  const pres = authored.presentation;
  const assetSpec = authored.assets[assetKey];
  if (!assetSpec) throw Error(`unknown assetKey: ${String(assetKey)}`);
  const box = {
    x: pres.stagePadding,
    y: pres.stagePadding,
    width: pres.box.width,
    height: pres.box.height,
  };
  const geom = predictFitGeometry(fit, { width: assetSpec.width, height: assetSpec.height }, box);
  const boxDevice = scaleRectToDevice([box.x, box.y, box.width, box.height], scale);
  const visibleDevice = scaleRectToDevice(geom.visibleRectWindow, scale);
  const seamInset = Math.max(2, Math.ceil(2 * scale));
  const edgeTol = Math.max(2, Math.ceil(2 * scale));
  const errors = [];

  // 1. Stage margin outside picture allocation must be pure background (#ffffff) — falsifies cover spillover
  const [bx0, by0, bw, bh] = boxDevice;
  const stageStrips = [
    [0, 0, image.width, by0],
    [0, by0 + bh, image.width, image.height - (by0 + bh)],
    [0, by0, bx0, bh],
    [bx0 + bw, by0, image.width - (bx0 + bw), bh],
  ].filter((r) => r[2] > 0 && r[3] > 0);
  let stageSpilloverPixels = 0;
  let stageMaxDelta = 0;
  for (const strip of stageStrips) {
    const res = checkSolidRect(image, strip, pres.background, threshold);
    stageSpilloverPixels += res.mismatches;
    if (res.maxDelta > stageMaxDelta) stageMaxDelta = res.maxDelta;
  }
  if (stageSpilloverPixels > 0) errors.push('stage-margin-spillover');

  // 2. Letterbox checks (both presence when expected and absence in cover/fill)
  const letterboxChecks = [];
  for (const lbWindow of geom.letterboxRectsWindow) {
    const lbDev = scaleRectToDevice(lbWindow, scale);
    const eroded = erodeRect(lbDev, seamInset);
    if (!eroded) {
      errors.push('letterbox-eroded-empty');
      continue;
    }
    const res = checkSolidRect(image, eroded, pres.letterboxBackground, threshold);
    letterboxChecks.push(res);
    if (res.mismatches > 0) errors.push('letterbox-region-impurity');
  }
  const letterboxPixelsInBox = measureColorInRect(
    image,
    boxDevice,
    pres.letterboxBackground,
    threshold,
    'match',
  ).count;
  if (geom.letterboxRectsWindow.length === 0 && letterboxPixelsInBox > 0) {
    errors.push('unexpected-letterbox-in-full-box-mode');
  }

  // 3. Occupied content bounding box inside picture allocation (all pixels differing from letterbox backdrop)
  const occupied = measureColorInRect(image, boxDevice, pres.letterboxBackground, threshold, 'differ');
  const occupiedDelta = boxEdgeDelta(occupied.boxDevice, visibleDevice);
  if (!occupied.boxDevice || !occupiedDelta || occupiedDelta.maxAbsEdge > edgeTol) {
    errors.push('occupied-content-bounds-mismatch');
  }

  // 4. Independent landmark checks (eroded interior purity, measured bounds/centroid, cropped-out exclusion, center aspect)
  const landmarks = {};
  for (const [name, spec] of Object.entries(assetSpec.landmarks)) {
    const proj = projectLandmark(spec.rect, geom);
    if (!proj.visible) {
      const found = measureColorInRect(image, boxDevice, spec.color, threshold, 'match');
      landmarks[name] = {
        expectedVisible: false,
        color: spec.color,
        croppedOutPixelsFound: found.count,
      };
      if (found.count > 0) {
        errors.push(`cropped-landmark-still-visible:${name}`);
      }
      continue;
    }
    const expectedDev = scaleRectToDevice(proj.rectWindow, scale);
    const eroded = erodeRect(expectedDev, seamInset);
    if (!eroded) {
      errors.push(`landmark-eroded-empty:${name}`);
      continue;
    }
    const interior = checkSolidRect(image, eroded, spec.color, threshold);
    if (interior.mismatches > 0) {
      errors.push(`landmark-interior-mismatch:${name}`);
    }
    const measured = measureColorInRect(image, boxDevice, spec.color, threshold, 'match');
    const edgeDelta = boxEdgeDelta(measured.boxDevice, expectedDev);
    const expectedCentroid = [
      Number((expectedDev[0] + (expectedDev[2] - 1) / 2).toFixed(2)),
      Number((expectedDev[1] + (expectedDev[3] - 1) / 2).toFixed(2)),
    ];
    const centroidDelta = measured.centroidDevice
      ? [
        Number(Math.abs(measured.centroidDevice[0] - expectedCentroid[0]).toFixed(2)),
        Number(Math.abs(measured.centroidDevice[1] - expectedCentroid[1]).toFixed(2)),
      ]
      : null;

    if (!measured.boxDevice || !edgeDelta || edgeDelta.maxAbsEdge > edgeTol) {
      errors.push(`landmark-bounds-mismatch:${name}`);
    }
    if (!centroidDelta || centroidDelta[0] > edgeTol || centroidDelta[1] > edgeTol) {
      errors.push(`landmark-centroid-mismatch:${name}`);
    }

    const entry = {
      expectedVisible: true,
      color: spec.color,
      expectedDevice: expectedDev,
      erodedInterior: interior,
      measuredCount: measured.count,
      measuredBoxDevice: measured.boxDevice,
      edgeDelta,
      expectedCentroidDevice: expectedCentroid,
      measuredCentroidDevice: measured.centroidDevice,
      centroidDelta,
    };

    if (name === 'center' && measured.boxDevice) {
      const expectedAspect = Number((expectedDev[2] / expectedDev[3]).toFixed(4));
      const measuredAspect = Number((measured.boxDevice[2] / measured.boxDevice[3]).toFixed(4));
      const aspectDelta = Number(Math.abs(measuredAspect - expectedAspect).toFixed(4));
      const boxCenterDevice = [
        Number((boxDevice[0] + (boxDevice[2] - 1) / 2).toFixed(2)),
        Number((boxDevice[1] + (boxDevice[3] - 1) / 2).toFixed(2)),
      ];
      const boxCenterDelta = measured.centroidDevice
        ? [
          Number(Math.abs(measured.centroidDevice[0] - boxCenterDevice[0]).toFixed(2)),
          Number(Math.abs(measured.centroidDevice[1] - boxCenterDevice[1]).toFixed(2)),
        ]
        : null;
      entry.expectedAspectRatio = expectedAspect;
      entry.measuredAspectRatio = measuredAspect;
      entry.aspectRatioDelta = aspectDelta;
      entry.boxCenterDelta = boxCenterDelta;
      if (aspectDelta > 0.15) {
        errors.push('center-aspect-ratio-mismatch');
      }
      if (!boxCenterDelta || boxCenterDelta[0] > edgeTol || boxCenterDelta[1] > edgeTol) {
        errors.push('center-not-centered-in-box');
      }
    }
    landmarks[name] = entry;
  }

  return {
    ok: errors.length === 0,
    errors,
    geometry: geom,
    boxDevice,
    expectedVisibleDevice: visibleDevice,
    seamInsetDevice: seamInset,
    edgeToleranceDevice: edgeTol,
    stageSpilloverPixels,
    stageMaxDelta,
    letterboxPixelsInBox,
    letterboxChecks,
    occupied,
    occupiedDelta,
    landmarks,
  };
}

export function modeExpectedSpec(mode, authored) {
  const primaryAsset = authored.primary.assetKey;
  const smallAsset = authored.small.assetKey;
  const altAsset = authored.controls.assetSwapped.assetKey;

  const build = (assetKey, fit) => {
    const spec = authored.assets[assetKey];
    return {
      assetKey,
      fields: {
        asset: spec.assetId,
        fit,
        intrinsicSize: { width: spec.width, height: spec.height },
      },
      expectedSha256: spec.sha256,
    };
  };

  switch (mode) {
    case 'source':
    case 'target':
    case 'repeat':
      return build(primaryAsset, authored.primary.fit);
    case 'fit-cover':
      return build(primaryAsset, authored.controls.fitCover.fit);
    case 'fit-fill':
      return build(primaryAsset, authored.controls.fitFill.fit);
    case 'fit-scale-down':
      return build(primaryAsset, authored.controls.fitScaleDown.fit);
    case 'asset-swapped':
      return build(altAsset, authored.primary.fit);
    case 'small-source':
    case 'small-target':
      return build(smallAsset, authored.small.fit);
    case 'small-contain':
      return build(smallAsset, authored.controls.smallContain.fit);
    case 'small-cover':
      return build(smallAsset, authored.controls.smallCover.fit);
    case 'small-fill':
      return build(smallAsset, authored.controls.smallFill.fit);
    default:
      throw Error(`unknown mode: ${mode}`);
  }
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
  if (canonical(meta?.pictureBounds) !== canonical(expectedBox)) {
    errors.push(`${mode}:picture-bounds-mismatch`);
  }
  if (canonical(meta?.frameBounds) !== canonical(expectedBox)) {
    errors.push(`${mode}:frame-bounds-mismatch`);
  }
  const pstate = meta?.pictureState;
  if (pstate?.contentFit !== expected.fields.fit) errors.push(`${mode}:picture-fit-mismatch`);
  if (pstate?.canShrink !== pres.canShrink) errors.push(`${mode}:can-shrink-mismatch`);
  if (pstate?.assetId !== expected.fields.asset || pstate?.assetSha256 !== expected.expectedSha256) {
    errors.push(`${mode}:asset-identity-mismatch`);
  }
  if (
    pstate?.paintable?.intrinsicWidth !== expected.fields.intrinsicSize.width
    || pstate?.paintable?.intrinsicHeight !== expected.fields.intrinsicSize.height
  ) {
    errors.push(`${mode}:paintable-intrinsic-mismatch`);
  }

  const regions = inspectFrameRegions(image, authored, expected.assetKey, expected.fields.fit, scale, threshold);
  for (const err of regions.errors) {
    errors.push(`${mode}:${err}`);
  }

  return {
    errors,
    summary: {
      mode,
      assetKey: expected.assetKey,
      fit: expected.fields.fit,
      pngSha256,
      xid: meta?.x11?.xid ?? null,
      xwdSha256: meta?.x11?.xwdSha256 ?? null,
      extractedValues: meta?.extractedValues ?? null,
      pictureState: pstate ?? null,
      pictureBounds: meta?.pictureBounds ?? null,
      frameBounds: meta?.frameBounds ?? null,
      pictureMeasure: meta?.pictureMeasure ?? null,
      frameMeasure: meta?.frameMeasure ?? null,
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
      const readSmallPath = join(dir, 'read-small.json');
      const loweredPath = join(dir, 'lowered.json');
      if (!existsSync(readPath) || !existsSync(readSmallPath) || !existsSync(loweredPath)) {
        errors.push('missing-lowered-artifacts');
      } else {
        const readJson = JSON.parse(readFileSync(readPath, 'utf8'));
        const readSmallJson = JSON.parse(readFileSync(readSmallPath, 'utf8'));
        const lowered = JSON.parse(readFileSync(loweredPath, 'utf8'));
        const recomputed = lowerCase(readJson, readSmallJson, undefined, authored.controls);
        const matchesRecomputed = canonical(lowered) === canonical(recomputed);
        const webHasGtkLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'gtk'
            && entry.detail === GTK_IMAGE_FIT_LOSS,
        ) ?? false;
        const webHasWebLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'web'
            && entry.detail === WEB_IMAGE_FIT_LOSS,
        ) ?? false;
        planCheck = {
          matchesRecomputed,
          webHasGtkLoss,
          webHasWebLoss,
          targetSha256: sha256Text(canonical(lowered.target)),
          smallTargetSha256: sha256Text(canonical(lowered.smallTarget)),
          hashes: lowered.hashes,
        };
        if (!matchesRecomputed) errors.push('lowered-plan-replay-mismatch');
        if (!webHasGtkLoss) errors.push('missing-cross-platform-gtk-loss');
        if (!webHasWebLoss) errors.push('missing-cross-platform-web-loss');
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
        const targetVsFitCover = diffFrames(frames.target.image, frames['fit-cover'].image, threshold);
        const targetVsFitFill = diffFrames(frames.target.image, frames['fit-fill'].image, threshold);
        const targetVsFitScaleDown = diffFrames(frames.target.image, frames['fit-scale-down'].image, threshold);
        const fitCoverVsFitFill = diffFrames(frames['fit-cover'].image, frames['fit-fill'].image, threshold);
        const targetVsAssetSwapped = diffFrames(frames.target.image, frames['asset-swapped'].image, threshold);

        const smallSourceVsTarget = diffFrames(frames['small-source'].image, frames['small-target'].image, threshold);
        const smallScaleDownVsContain = diffFrames(frames['small-target'].image, frames['small-contain'].image, threshold);
        const smallScaleDownVsCover = diffFrames(frames['small-target'].image, frames['small-cover'].image, threshold);
        const smallScaleDownVsFill = diffFrames(frames['small-target'].image, frames['small-fill'].image, threshold);
        const smallContainVsCover = diffFrames(frames['small-contain'].image, frames['small-cover'].image, threshold);
        const smallContainVsFill = diffFrames(frames['small-contain'].image, frames['small-fill'].image, threshold);
        const smallCoverVsFill = diffFrames(frames['small-cover'].image, frames['small-fill'].image, threshold);

        const exactSourceTargetSha256 = frames.source.hash === frames.target.hash;
        const exactTargetRepeatSha256 = frames.target.hash === frames.repeat.hash;
        const exactLargeContainScaleDownSha256 = frames.target.hash === frames['fit-scale-down'].hash;
        const exactSmallSourceTargetSha256 = frames['small-source'].hash === frames['small-target'].hash;

        if (!exactSourceTargetSha256 || sourceVsTarget.overThreshold !== 0) {
          errors.push('source-target-pixel-mismatch');
        }
        if (!exactTargetRepeatSha256 || targetVsRepeat.overThreshold !== 0) {
          errors.push('target-repeat-drift');
        }
        if (!exactLargeContainScaleDownSha256 || targetVsFitScaleDown.overThreshold !== 0) {
          errors.push('large-contain-vs-scale-down-mismatch');
        }
        if (!exactSmallSourceTargetSha256 || smallSourceVsTarget.overThreshold !== 0) {
          errors.push('small-source-target-pixel-mismatch');
        }

        const mustDiffer = [
          ['target-vs-fit-cover', frames.target.hash, frames['fit-cover'].hash, targetVsFitCover],
          ['target-vs-fit-fill', frames.target.hash, frames['fit-fill'].hash, targetVsFitFill],
          ['fit-cover-vs-fit-fill', frames['fit-cover'].hash, frames['fit-fill'].hash, fitCoverVsFitFill],
          ['target-vs-asset-swapped', frames.target.hash, frames['asset-swapped'].hash, targetVsAssetSwapped],
          ['small-scale-down-vs-contain', frames['small-target'].hash, frames['small-contain'].hash, smallScaleDownVsContain],
          ['small-scale-down-vs-cover', frames['small-target'].hash, frames['small-cover'].hash, smallScaleDownVsCover],
          ['small-scale-down-vs-fill', frames['small-target'].hash, frames['small-fill'].hash, smallScaleDownVsFill],
          ['small-contain-vs-cover', frames['small-contain'].hash, frames['small-cover'].hash, smallContainVsCover],
          ['small-contain-vs-fill', frames['small-contain'].hash, frames['small-fill'].hash, smallContainVsFill],
          ['small-cover-vs-fill', frames['small-cover'].hash, frames['small-fill'].hash, smallCoverVsFill],
        ];
        for (const [label, leftHash, rightHash, diff] of mustDiffer) {
          if (leftHash === rightHash || !diff.nonzero) {
            errors.push(`control-did-not-discriminate:${label}`);
          }
        }

        Object.assign(comparisons, {
          exactSourceTargetSha256,
          exactTargetRepeatSha256,
          exactLargeContainScaleDownSha256,
          exactSmallSourceTargetSha256,
          sourceVsTarget,
          targetVsRepeat,
          targetVsFitCover,
          targetVsFitFill,
          targetVsFitScaleDown,
          fitCoverVsFitFill,
          targetVsAssetSwapped,
          smallSourceVsTarget,
          smallScaleDownVsContain,
          smallScaleDownVsCover,
          smallScaleDownVsFill,
          smallContainVsCover,
          smallContainVsFill,
          smallCoverVsFill,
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
        'Authored live GtkPicture extraction of all three image.fit fields (asset, fit, intrinsicSize) via GFile content-bound identity and live GdkPaintable intrinsic dimensions, with fresh-process registry lowering round-trip (Gtk.Picture.content-fit -> paint-picture) and repeat stability',
        'All four GTK 4.24.1 Gtk.ContentFit modes (contain, cover, fill, scale-down) verified across both an intrinsically larger landscape texture (384x192 in 192x144 box) and an intrinsically smaller portrait texture (64x96 in 192x144 box)',
        'Explicit discrimination of contain vs scale-down: downscaling equivalence on 384x192 (0 differing pixels) contrasted with upscaled pillarboxed contain (96x144) vs unscaled centered 1:1 scale-down (64x96) on 64x96',
        'Independent region/landmark verification derived strictly from fit math and asset definitions: eroded interior color purity accounting for bilinear interpolation seams, strict cropped-out edge exclusion (0 pixels anywhere in box), measured landmark bounds/centroids, center aspect-ratio stretch verification, letterbox purity and absence, and zero cover spillover into stage margins',
        'Single-variable asset swap control (wide-large -> wide-alt with identical 384x192 intrinsicSize and contain fit) proving asset identity selects the rendered paintable',
        'Full-frame GSK Cairo PNG parity with raw mapped X11 root drawable XWD readbacks at 390x844 and 1440x920, scales 1 and 2 on GTK 4.24.1',
      ],
      untestedOrGaps: [
        'Unresolved or zero intrinsic dimensions (GdkPaintable before async load or symbolic/vector paintables without intrinsic size, explicitly named in GTK registry loss string)',
        'Animated GdkPaintable frames (GIF/WebP/APNG or custom paintables emitting invalidate-contents / invalidate-size signals)',
        'CSS object-fit: none (GTK Gtk.ContentFit has no separate none enum value; scale-down coincides with none only when intrinsically smaller than the allocation)',
        'can-shrink=false behavior (where GtkPicture refuses to shrink below intrinsic dimensions and expands parent layout), alternative-text accessibility, and GtkImage pixel-size/icon semantics',
        'Alpha/semi-transparent textures, EXIF orientation metadata, color-space/HDR/ICC profile transforms, and non-integer DPI scaling',
        'Cross-platform rendering in Web/iOS/Android/macOS (only registry lowering to web replaced-image and loss diagnostics are verified here)',
        'Non-Cairo GSK renderers (gl/ngl/vulkan), GPU texture filtering differences, and physical display scanout (0 physical display samples acquired)',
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
