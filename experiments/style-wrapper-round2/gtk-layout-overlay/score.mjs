import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import { canonical, GTK_OVERLAY_LOSS, sha256Text } from './lower.mjs';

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
  'shifted',
  'measure-false-source',
  'measure-true-source',
  'measure-dropped',
  'measure-replayed',
];

const ALIGN_AXES = {
  fill: ['fill', 'fill'],
  topStart: ['start', 'start'],
  topCenter: ['center', 'start'],
  topEnd: ['end', 'start'],
  centerStart: ['start', 'center'],
  center: ['center', 'center'],
  centerEnd: ['end', 'center'],
  bottomStart: ['start', 'end'],
  bottomCenter: ['center', 'end'],
  bottomEnd: ['end', 'end'],
};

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

function intersectRect(a, b) {
  const x0 = Math.max(a[0], b[0]);
  const y0 = Math.max(a[1], b[1]);
  const x1 = Math.min(a[0] + a[2], b[0] + b[2]);
  const y1 = Math.min(a[1] + a[3], b[1] + b[3]);
  if (x1 <= x0 || y1 <= y0) return null;
  return [x0, y0, x1 - x0, y1 - y0];
}

export function expectedPlacement(authored, { children, alignment, offsets, childClip = 'visible', measureOverlay = [] }) {
  const specs = Object.fromEntries(authored.children.map((child) => [child.id, child]));
  const mainId = children[0];
  const mainSpec = specs[mainId];
  const mainOff = offsets[mainId];

  let minW = mainSpec.width + mainOff.start + mainOff.end;
  let minH = mainSpec.height + mainOff.top + mainOff.bottom;
  for (const measuredId of measureOverlay) {
    const spec = specs[measuredId];
    const off = offsets[measuredId];
    minW = Math.max(minW, spec.width + off.start + off.end);
    minH = Math.max(minH, spec.height + off.top + off.bottom);
  }

  const overlayMeasure = {
    horizontal: { min: minW, nat: minW },
    vertical: { min: minH, nat: minH },
  };
  const overlayBounds = [0, 0, minW, minH];
  const bounds = {};

  for (const id of children) {
    const spec = specs[id];
    const off = offsets[id];
    const axes = ALIGN_AXES[alignment[id]];
    if (!axes) throw Error(`unsupported alignment: ${String(alignment[id])}`);
    const [hAlign, vAlign] = axes;

    let x;
    let w;
    if (hAlign === 'fill') {
      x = off.start;
      w = Math.max(spec.width, minW - off.start - off.end);
    } else if (hAlign === 'start') {
      x = off.start;
      w = spec.width;
    } else if (hAlign === 'end') {
      x = minW - off.end - spec.width;
      w = spec.width;
    } else {
      x = off.start + Math.floor((minW - off.start - off.end - spec.width) / 2);
      w = spec.width;
    }

    let y;
    let h;
    if (vAlign === 'fill') {
      y = off.top;
      h = Math.max(spec.height, minH - off.top - off.bottom);
    } else if (vAlign === 'start') {
      y = off.top;
      h = spec.height;
    } else if (vAlign === 'end') {
      y = minH - off.bottom - spec.height;
      h = spec.height;
    } else {
      y = off.top + Math.floor((minH - off.top - off.bottom - spec.height) / 2);
      h = spec.height;
    }

    bounds[id] = [x, y, w, h];
  }

  const overlaps = [];
  for (let i = 1; i < children.length; i += 1) {
    for (let j = i + 1; j < children.length; j += 1) {
      const bottom = children[i];
      const top = children[j];
      const rect = intersectRect(bounds[bottom], bounds[top]);
      if (rect) {
        overlaps.push({
          bottom,
          top,
          rect,
          logicalPixels: rect[2] * rect[3],
        });
      }
    }
  }

  return {
    children: [...children],
    alignment,
    offsets,
    childClip,
    measureOverlay: [...measureOverlay],
    overlayMeasure,
    overlayBounds,
    bounds,
    overlaps,
  };
}

function logicalColorAt(authored, placement, x, y) {
  const specs = Object.fromEntries(authored.children.map((child) => [child.id, child]));
  let color = authored.background.toLowerCase();
  for (const id of placement.children) {
    const rect = placement.bounds[id];
    if (x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3]) {
      color = specs[id].color.toLowerCase();
    }
  }
  return color;
}

export function expectedDiffDevicePixels(authored, leftPlacement, rightPlacement, scale) {
  let maxW = Math.max(leftPlacement.overlayBounds[2], rightPlacement.overlayBounds[2]);
  let maxH = Math.max(leftPlacement.overlayBounds[3], rightPlacement.overlayBounds[3]);
  for (const placement of [leftPlacement, rightPlacement]) {
    for (const id of placement.children) {
      const rect = placement.bounds[id];
      maxW = Math.max(maxW, rect[0] + rect[2]);
      maxH = Math.max(maxH, rect[1] + rect[3]);
    }
  }
  let logicalDiff = 0;
  for (let y = 0; y < maxH; y += 1) {
    for (let x = 0; x < maxW; x += 1) {
      if (
        logicalColorAt(authored, leftPlacement, x, y)
        !== logicalColorAt(authored, rightPlacement, x, y)
      ) {
        logicalDiff += 1;
      }
    }
  }
  return logicalDiff * scale * scale;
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

export function verifyFrameAgainstExpected(image, authored, placement, scale) {
  const specs = Object.fromEntries(authored.children.map((child) => [child.id, child]));
  const bg = parseHexRgba(authored.background).u32;
  const layers = placement.children.map((id) => {
    const rect = placement.bounds[id];
    const x0 = Math.round(rect[0] * scale);
    const y0 = Math.round(rect[1] * scale);
    const x1 = Math.round((rect[0] + rect[2]) * scale);
    const y1 = Math.round((rect[1] + rect[3]) * scale);
    return {
      id,
      u32: parseHexRgba(specs[id].color).u32,
      x0,
      y0,
      x1,
      y1,
      expectedVisible: 0,
      matchedVisible: 0,
      outsideMatch: 0,
      minX: Infinity,
      minY: Infinity,
      maxX: -1,
      maxY: -1,
    };
  });

  const overlapChecks = placement.overlaps.map((entry) => ({
    bottom: entry.bottom,
    top: entry.top,
    logicalRect: entry.rect,
    x0: Math.round(entry.rect[0] * scale),
    y0: Math.round(entry.rect[1] * scale),
    x1: Math.round((entry.rect[0] + entry.rect[2]) * scale),
    y1: Math.round((entry.rect[1] + entry.rect[3]) * scale),
    topU32: parseHexRgba(specs[entry.top].color).u32,
    bottomU32: parseHexRgba(specs[entry.bottom].color).u32,
    devicePixels: 0,
    topColorMatches: 0,
    bottomColorMatches: 0,
    otherPixels: 0,
  }));

  let unexpectedPixels = 0;
  let firstUnexpected = null;
  const { width, height, data } = image;

  for (let py = 0; py < height; py += 1) {
    for (let px = 0; px < width; px += 1) {
      const idx = (py * width + px) * 4;
      const actual = data.readUInt32BE(idx);
      let expected = bg;
      let winner = null;
      for (const layer of layers) {
        if (px >= layer.x0 && px < layer.x1 && py >= layer.y0 && py < layer.y1) {
          expected = layer.u32;
          winner = layer;
        }
      }

      if (winner) {
        winner.expectedVisible += 1;
        if (actual === winner.u32) {
          winner.matchedVisible += 1;
        }
      }
      for (const layer of layers) {
        if (actual === layer.u32) {
          if (px < layer.minX) layer.minX = px;
          if (py < layer.minY) layer.minY = py;
          if (px > layer.maxX) layer.maxX = px;
          if (py > layer.maxY) layer.maxY = py;
          if (winner !== layer) {
            layer.outsideMatch += 1;
          }
        }
      }

      for (const ov of overlapChecks) {
        if (px >= ov.x0 && px < ov.x1 && py >= ov.y0 && py < ov.y1) {
          ov.devicePixels += 1;
          if (actual === ov.topU32) ov.topColorMatches += 1;
          else if (actual === ov.bottomU32) ov.bottomColorMatches += 1;
          else ov.otherPixels += 1;
        }
      }

      if (actual !== expected) {
        unexpectedPixels += 1;
        if (!firstUnexpected) {
          firstUnexpected = {
            x: px,
            y: py,
            actual: actual.toString(16).padStart(8, '0'),
            expected: expected.toString(16).padStart(8, '0'),
          };
        }
      }
    }
  }

  const children = {};
  let allChildrenAgree = true;
  for (const layer of layers) {
    const measuredVisibleBox = layer.maxX >= 0
      ? {
          x: layer.minX,
          y: layer.minY,
          width: layer.maxX - layer.minX + 1,
          height: layer.maxY - layer.minY + 1,
        }
      : null;
    const agrees = layer.expectedVisible > 0
      && layer.matchedVisible === layer.expectedVisible
      && layer.outsideMatch === 0
      && measuredVisibleBox !== null;
    if (!agrees) allChildrenAgree = false;
    children[layer.id] = {
      expectedAllocationDeviceBox: {
        x: layer.x0,
        y: layer.y0,
        width: layer.x1 - layer.x0,
        height: layer.y1 - layer.y0,
      },
      measuredVisibleDeviceBox: measuredVisibleBox,
      expectedVisiblePixels: layer.expectedVisible,
      matchedVisiblePixels: layer.matchedVisible,
      outsideMatch: layer.outsideMatch,
      agrees,
    };
  }

  const overlaps = overlapChecks.map((ov) => {
    const agrees = ov.devicePixels > 0
      && ov.topColorMatches === ov.devicePixels
      && ov.bottomColorMatches === 0
      && ov.otherPixels === 0;
    return {
      bottom: ov.bottom,
      top: ov.top,
      logicalRect: ov.logicalRect,
      deviceBox: { x: ov.x0, y: ov.y0, width: ov.x1 - ov.x0, height: ov.y1 - ov.y0 },
      devicePixels: ov.devicePixels,
      topColorMatches: ov.topColorMatches,
      bottomColorMatches: ov.bottomColorMatches,
      otherPixels: ov.otherPixels,
      agrees,
    };
  });
  const allOverlapsAgree = overlaps.length > 0 && overlaps.every((entry) => entry.agrees);

  return {
    unexpectedPixels,
    firstUnexpected,
    allChildrenAgree,
    allOverlapsAgree,
    children,
    overlaps,
  };
}

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function sha256Buffer(buffer) {
  return createHash('sha256').update(buffer).digest('hex');
}

export function modeExpectedConfig(authored, mode) {
  if (mode === 'source' || mode === 'target' || mode === 'repeat') {
    return structuredClone(authored.primary);
  }
  if (mode === 'reordered') {
    const cfg = structuredClone(authored.primary);
    cfg.children = [cfg.children[0], cfg.children[2], cfg.children[1], ...cfg.children.slice(3)];
    return cfg;
  }
  if (mode === 'shifted') {
    const cfg = structuredClone(authored.primary);
    cfg.alignment[authored.shiftedControl.child] = authored.shiftedControl.alignment;
    cfg.offsets[authored.shiftedControl.child] = structuredClone(authored.shiftedControl.offsets);
    return cfg;
  }
  if (mode === 'measure-false-source' || mode === 'measure-dropped') {
    return {
      children: [...authored.measureControl.children],
      alignment: structuredClone(authored.measureControl.alignment),
      offsets: structuredClone(authored.measureControl.offsets),
      childClip: authored.measureControl.childClip,
      measureOverlay: [...authored.measureControl.measureFalse],
    };
  }
  if (mode === 'measure-true-source' || mode === 'measure-replayed') {
    return {
      children: [...authored.measureControl.children],
      alignment: structuredClone(authored.measureControl.alignment),
      offsets: structuredClone(authored.measureControl.offsets),
      childClip: authored.measureControl.childClip,
      measureOverlay: [...authored.measureControl.measureTrue],
    };
  }
  throw Error(`unknown mode: ${String(mode)}`);
}

export function scoreEvidence(rootDir, options = {}) {
  const authored = options.authored ?? readJson(options.authoredPath ?? join(here, 'authored.json'));
  const viewports = options.viewports ?? DEFAULT_VIEWPORTS;
  const scales = options.scales ?? DEFAULT_SCALES;
  const threshold = options.threshold ?? CHANNEL_THRESHOLD;

  const primaryExpectedFields = {
    children: authored.primary.children,
    alignment: authored.primary.alignment,
    offsets: authored.primary.offsets,
    childClip: authored.primary.childClip,
  };
  const reorderedExpectedFields = {
    ...primaryExpectedFields,
    children: [
      authored.primary.children[0],
      authored.primary.children[2],
      authored.primary.children[1],
      ...authored.primary.children.slice(3),
    ],
  };
  const shiftedExpectedFields = {
    ...primaryExpectedFields,
    alignment: {
      ...authored.primary.alignment,
      [authored.shiftedControl.child]: authored.shiftedControl.alignment,
    },
    offsets: {
      ...authored.primary.offsets,
      [authored.shiftedControl.child]: authored.shiftedControl.offsets,
    },
  };
  const measureExpectedFields = {
    children: authored.measureControl.children,
    alignment: authored.measureControl.alignment,
    offsets: authored.measureControl.offsets,
    childClip: authored.measureControl.childClip,
  };

  const cases = [];
  let scoredSampleCount = 0;
  let scoredFrames = 0;

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const dir = join(rootDir, `${width}-${scale}`);
      const errors = [];
      const loweredPath = join(dir, 'lowered.json');
      let planCheck = { ok: false };

      if (!existsSync(loweredPath)) {
        errors.push('missing-lowered-json');
      } else {
        const lowered = readJson(loweredPath);
        const hashes = {
          fact: sha256Text(canonical(lowered.fact)),
          target: sha256Text(canonical(lowered.target)),
          repeat: sha256Text(canonical(lowered.repeat)),
          reordered: sha256Text(canonical(lowered.reordered)),
          shifted: sha256Text(canonical(lowered.shifted)),
          primaryCrossPlatformWeb: sha256Text(canonical(lowered.primaryCrossPlatformWeb)),
          measureFalseFact: sha256Text(canonical(lowered.measureFalseFact)),
          measureFalseTarget: sha256Text(canonical(lowered.measureFalseTarget)),
          measureTrueFact: sha256Text(canonical(lowered.measureTrueFact)),
          measureTrueDropped: sha256Text(canonical(lowered.measureTrueDropped)),
          measureTrueReplayed: sha256Text(canonical(lowered.measureTrueReplayed)),
          measureTrueCrossPlatformWeb: sha256Text(canonical(lowered.measureTrueCrossPlatformWeb)),
        };
        const opsOk = lowered.fact?.meaning === 'layout.overlay'
          && lowered.fact?.source?.operation === 'Gtk.Overlay'
          && lowered.target?.operation === 'overlay-child'
          && lowered.repeat?.operation === 'overlay-child'
          && lowered.reordered?.operation === 'overlay-child'
          && lowered.shifted?.operation === 'overlay-child'
          && lowered.primaryCrossPlatformWeb?.operation === 'positioned-box'
          && lowered.measureFalseFact?.meaning === 'layout.overlay'
          && lowered.measureFalseTarget?.operation === 'overlay-child'
          && lowered.measureTrueFact?.meaning === 'layout.overlay'
          && lowered.measureTrueDropped?.operation === 'overlay-child'
          && lowered.measureTrueReplayed?.operation === 'overlay-child'
          && lowered.measureTrueCrossPlatformWeb?.operation === 'positioned-box';
        const fieldsOk = canonical(lowered.target?.fields) === canonical(primaryExpectedFields)
          && canonical(lowered.repeat?.fields) === canonical(primaryExpectedFields)
          && canonical(lowered.reordered?.fields) === canonical(reorderedExpectedFields)
          && canonical(lowered.shifted?.fields) === canonical(shiftedExpectedFields)
          && canonical(lowered.measureFalseTarget?.fields) === canonical(measureExpectedFields)
          && canonical(lowered.measureTrueDropped?.fields) === canonical(measureExpectedFields)
          && canonical(lowered.measureTrueReplayed?.fields) === canonical(measureExpectedFields);
        const diagnosticsOk = Array.isArray(lowered.fact?.diagnostics)
          && lowered.fact.diagnostics.length === 0
          && Array.isArray(lowered.target?.diagnostics)
          && lowered.target.diagnostics.length === 0
          && canonical(lowered.target?.platformFields) === '{}'
          && Array.isArray(lowered.measureFalseFact?.diagnostics)
          && lowered.measureFalseFact.diagnostics.length === 0
          && canonical(lowered.measureTrueFact?.source?.residual) === canonical({
            measureOverlay: authored.measureControl.measureTrue,
          })
          && lowered.measureTrueFact?.diagnostics?.some(
            (d) => d.code === 'platform-specific-field' && d.field === 'measureOverlay',
          )
          && canonical(lowered.measureTrueDropped?.platformFields) === '{}'
          && canonical(lowered.measureTrueReplayed?.platformFields) === canonical({
            measureOverlay: authored.measureControl.measureTrue,
          })
          && canonical(lowered.measureTrueCrossPlatformWeb?.platformFields) === '{}'
          && lowered.measureTrueCrossPlatformWeb?.diagnostics?.some(
            (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_OVERLAY_LOSS,
          );
        const distinctOk = hashes.fact !== hashes.target
          && hashes.repeat === hashes.target
          && hashes.reordered !== hashes.target
          && hashes.shifted !== hashes.target
          && hashes.reordered !== hashes.shifted
          && hashes.measureTrueDropped !== hashes.measureTrueReplayed;

        if (!opsOk) errors.push('bad-plan-operations');
        if (!fieldsOk) errors.push('bad-plan-fields');
        if (!diagnosticsOk) errors.push('bad-plan-diagnostics');
        if (!distinctOk) errors.push('bad-plan-distinctness');

        planCheck = {
          ok: opsOk && fieldsOk && diagnosticsOk && distinctOk,
          hashes,
        };
      }

      const frames = {};
      const rows = [];
      for (const mode of ALL_MODES) {
        const metaPath = join(dir, `${mode}.json`);
        const pngPath = join(dir, `${mode}.png`);
        if (!existsSync(metaPath) || !existsSync(pngPath)) {
          errors.push(`missing-${mode}`);
          continue;
        }
        const meta = readJson(metaPath);
        const pngBytes = readFileSync(pngPath);
        const hash = sha256Buffer(pngBytes);
        const image = decodePng(pngBytes);
        scoredFrames += 1;
        scoredSampleCount += image.width * image.height;

        const cfg = modeExpectedConfig(authored, mode);
        const expected = expectedPlacement(authored, cfg);

        if (meta.gtk !== PINNED_GTK_VERSION) errors.push(`${mode}-gtk-version-${String(meta.gtk)}`);
        if (hash !== meta.capture?.sha256) errors.push(`${mode}-sha256-mismatch`);
        if (image.width !== width * scale || image.height !== height * scale) {
          errors.push(`${mode}-texture-dimensions`);
        }
        if (
          canonical(meta.liveOverlay?.children) !== canonical(cfg.children)
          || canonical(meta.liveOverlay?.alignment) !== canonical(cfg.alignment)
          || canonical(meta.liveOverlay?.offsets) !== canonical(cfg.offsets)
          || meta.liveOverlay?.childClip !== cfg.childClip
          || canonical(meta.liveOverlay?.measureOverlay) !== canonical(cfg.measureOverlay)
          || canonical(meta.liveOverlay?.clipOverlay) !== '[]'
        ) {
          errors.push(`${mode}-live-overlay-mismatch`);
        }
        if (canonical(meta.overlayMeasure) !== canonical(expected.overlayMeasure)) {
          errors.push(`${mode}-overlay-measure-mismatch`);
        }
        if (canonical(meta.overlayBounds) !== canonical(expected.overlayBounds)) {
          errors.push(`${mode}-overlay-bounds-mismatch`);
        }
        if (canonical(meta.bounds) !== canonical(expected.bounds)) {
          errors.push(`${mode}-child-bounds-mismatch`);
        }

        const pixelCheck = verifyFrameAgainstExpected(image, authored, expected, scale);
        if (pixelCheck.unexpectedPixels !== 0) {
          errors.push(`${mode}-unexpected-pixels-${pixelCheck.unexpectedPixels}`);
        }
        if (!pixelCheck.allChildrenAgree) {
          errors.push(`${mode}-pixel-box-mismatch`);
        }
        if (!pixelCheck.allOverlapsAgree) {
          errors.push(`${mode}-occlusion-mismatch`);
        }

        frames[mode] = { meta, hash, image, expected, pixelCheck };
        rows.push({
          mode,
          sha256: hash,
          liveOverlay: meta.liveOverlay,
          expectedOverlayMeasure: expected.overlayMeasure,
          actualOverlayMeasure: meta.overlayMeasure,
          expectedOverlayBounds: expected.overlayBounds,
          actualOverlayBounds: meta.overlayBounds,
          expectedBounds: expected.bounds,
          actualBounds: meta.bounds,
          unexpectedPixels: pixelCheck.unexpectedPixels,
          pixelChildren: pixelCheck.children,
          overlaps: pixelCheck.overlaps,
        });
      }

      const comparisons = {};
      if (ALL_MODES.every((mode) => Boolean(frames[mode]))) {
        const sourceVsTarget = diffFrames(frames.source.image, frames.target.image, threshold);
        const targetVsRepeat = diffFrames(frames.target.image, frames.repeat.image, threshold);
        const targetVsReordered = diffFrames(frames.target.image, frames.reordered.image, threshold);
        const sourceVsReordered = diffFrames(frames.source.image, frames.reordered.image, threshold);
        const targetVsShifted = diffFrames(frames.target.image, frames.shifted.image, threshold);
        const sourceVsShifted = diffFrames(frames.source.image, frames.shifted.image, threshold);
        const measureTrueVsFalse = diffFrames(
          frames['measure-true-source'].image,
          frames['measure-false-source'].image,
          threshold,
        );
        const measureTrueVsDropped = diffFrames(
          frames['measure-true-source'].image,
          frames['measure-dropped'].image,
          threshold,
        );
        const measureDroppedVsFalse = diffFrames(
          frames['measure-dropped'].image,
          frames['measure-false-source'].image,
          threshold,
        );
        const measureTrueVsReplayed = diffFrames(
          frames['measure-true-source'].image,
          frames['measure-replayed'].image,
          threshold,
        );

        const expectedReorderDiff = expectedDiffDevicePixels(
          authored,
          frames.target.expected,
          frames.reordered.expected,
          scale,
        );
        const expectedShiftDiff = expectedDiffDevicePixels(
          authored,
          frames.target.expected,
          frames.shifted.expected,
          scale,
        );
        const expectedMeasureDiff = expectedDiffDevicePixels(
          authored,
          frames['measure-true-source'].expected,
          frames['measure-false-source'].expected,
          scale,
        );

        const exactSourceTargetSha256 = frames.source.hash === frames.target.hash;
        const exactTargetRepeatSha256 = frames.target.hash === frames.repeat.hash;
        const reorderPreservesBounds = canonical(frames.target.meta.overlayBounds) === canonical(frames.reordered.meta.overlayBounds)
          && canonical(frames.target.meta.bounds) === canonical(frames.reordered.meta.bounds);
        const reorderFlipsOcclusionWinner = frames.target.pixelCheck.overlaps[0]?.top === 'front'
          && frames.reordered.pixelCheck.overlaps[0]?.top === 'mid';
        const shiftChangesBounds = canonical(frames.target.meta.bounds.front) !== canonical(frames.shifted.meta.bounds.front);
        const measureChangesNaturalSize = canonical(frames['measure-true-source'].meta.overlayMeasure)
          !== canonical(frames['measure-false-source'].meta.overlayMeasure)
          && canonical(frames['measure-true-source'].meta.overlayBounds)
          !== canonical(frames['measure-false-source'].meta.overlayBounds);
        const exactMeasureDroppedFalseSha256 = frames['measure-dropped'].hash === frames['measure-false-source'].hash;
        const exactMeasureTrueReplayedSha256 = frames['measure-true-source'].hash === frames['measure-replayed'].hash;

        if (!exactSourceTargetSha256 || sourceVsTarget.overThreshold !== 0) {
          errors.push('source-target-pixel-mismatch');
        }
        if (!exactTargetRepeatSha256 || targetVsRepeat.overThreshold !== 0) {
          errors.push('target-repeat-drift');
        }
        if (
          !reorderPreservesBounds
          || !reorderFlipsOcclusionWinner
          || frames.target.hash === frames.reordered.hash
          || !targetVsReordered.nonzero
          || targetVsReordered.overThreshold !== expectedReorderDiff
          || sourceVsReordered.overThreshold !== expectedReorderDiff
        ) {
          errors.push('reordered-occlusion-control-mismatch');
        }
        if (
          !shiftChangesBounds
          || frames.target.hash === frames.shifted.hash
          || !targetVsShifted.nonzero
          || targetVsShifted.overThreshold !== expectedShiftDiff
          || sourceVsShifted.overThreshold !== expectedShiftDiff
        ) {
          errors.push('shifted-alignment-offset-control-mismatch');
        }
        if (
          !measureChangesNaturalSize
          || frames['measure-true-source'].hash === frames['measure-false-source'].hash
          || !measureTrueVsFalse.nonzero
          || measureTrueVsFalse.overThreshold !== expectedMeasureDiff
          || measureTrueVsDropped.overThreshold !== expectedMeasureDiff
        ) {
          errors.push('measure-overlay-natural-size-mismatch');
        }
        if (!exactMeasureDroppedFalseSha256 || measureDroppedVsFalse.overThreshold !== 0) {
          errors.push('measure-dropped-false-mismatch');
        }
        if (!exactMeasureTrueReplayedSha256 || measureTrueVsReplayed.overThreshold !== 0) {
          errors.push('measure-true-replayed-mismatch');
        }

        Object.assign(comparisons, {
          exactSourceTargetSha256,
          exactTargetRepeatSha256,
          reorderPreservesBounds,
          reorderFlipsOcclusionWinner,
          shiftChangesBounds,
          measureChangesNaturalSize,
          exactMeasureDroppedFalseSha256,
          exactMeasureTrueReplayedSha256,
          expectedReorderDiffPixels: expectedReorderDiff,
          expectedShiftDiffPixels: expectedShiftDiff,
          expectedMeasureDiffPixels: expectedMeasureDiff,
          sourceVsTarget,
          targetVsRepeat,
          targetVsReordered,
          sourceVsReordered,
          targetVsShifted,
          sourceVsShifted,
          measureTrueVsFalse,
          measureTrueVsDropped,
          measureDroppedVsFalse,
          measureTrueVsReplayed,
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
        'GtkOverlay main child + two opaque overlapping overlay children (topStart and bottomEnd alignment with widget margins)',
        'Fresh-process lowering round-trip through registry Gtk.Overlay -> overlay-child and repeat stability',
        'Single-variable layer reorder control with identical allocations and flipped occlusion in mid ∩ front',
        'Alignment and offset shift control changing bottomEnd -> topEnd and end/bottom -> top/end margins',
        'GtkOverlay measure-overlay false vs true on a larger overlay child (180x36 at margin-top=68, measured 180x104 > main 120x80) including residual extraction, cross-platform loss drop, and GTK replay',
        'GTK 4.24.1 measure(), overlayBounds, per-child compute_bounds(), full-frame GSK Cairo PNG pixels, and mapped X11 root XWD readbacks at 390x844 and 1440x920, scales 1 and 2',
      ],
      untestedOrGaps: [
        'childClip="bounds" / GtkOverlay:clip-overlay=true / GtkWidget:overflow=hidden clipping behavior (only default unclipped childClip="visible" is measured)',
        'GtkOverlay::get-child-position custom signal handlers and GtkScrolledWindow main-child content-relative overlay positioning',
        'Negative offsets (GTK widget margins are non-negative integers; negative-origin overflow requires transforms or get-child-position)',
        'Field-shape difference: GTK GtkOverlay aligns and offsets each child individually via per-child maps ({id -> alignment}, {id -> {start,top,end,bottom}}) rather than a single container alignment string and signed {x,y} offsets',
        'Cross-platform rendering in CSS position:absolute / SwiftUI ZStack / Compose Box (only registry lowering diagnostics are verified here)',
        'RTL margin-start/margin-end mirroring, semi-transparent compositing, and physical display scanout (0 physical display samples acquired)',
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
