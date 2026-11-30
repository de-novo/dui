import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import { canonical, GTK_AXIS_LOSS, sha256Text } from './lower.mjs';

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
  'flipped',
  'homogeneous-source',
  'homogeneous-dropped',
  'homogeneous-replayed',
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

export function expectedPlacement(authored, { axis, children, spacing, homogeneous = false }) {
  const specs = Object.fromEntries(authored.children.map((child) => [child.id, child]));
  const bounds = {};
  if (axis === 'horizontal') {
    const slotW = homogeneous ? Math.max(...children.map((id) => specs[id].width)) : null;
    let cursor = 0;
    let maxH = 0;
    for (let index = 0; index < children.length; index += 1) {
      const id = children[index];
      const spec = specs[id];
      bounds[id] = [cursor, 0, spec.width, spec.height];
      const advance = homogeneous ? slotW : spec.width;
      cursor += advance + (index < children.length - 1 ? spacing : 0);
      if (spec.height > maxH) maxH = spec.height;
    }
    return { boxBounds: [0, 0, cursor, maxH], bounds };
  }
  if (axis === 'vertical') {
    const slotH = homogeneous ? Math.max(...children.map((id) => specs[id].height)) : null;
    let cursor = 0;
    let maxW = 0;
    for (let index = 0; index < children.length; index += 1) {
      const id = children[index];
      const spec = specs[id];
      bounds[id] = [0, cursor, spec.width, spec.height];
      const advance = homogeneous ? slotH : spec.height;
      cursor += advance + (index < children.length - 1 ? spacing : 0);
      if (spec.width > maxW) maxW = spec.width;
    }
    return { boxBounds: [0, 0, maxW, cursor], bounds };
  }
  throw Error(`unsupported axis: ${String(axis)}`);
}

function logicalColorAt(authored, bounds, x, y) {
  for (const child of authored.children) {
    const rect = bounds[child.id];
    if (x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3]) {
      return child.color.toLowerCase();
    }
  }
  return authored.background.toLowerCase();
}

export function expectedDiffDevicePixels(authored, leftPlacement, rightPlacement, scale) {
  const maxW = Math.max(leftPlacement.boxBounds[2], rightPlacement.boxBounds[2]);
  const maxH = Math.max(leftPlacement.boxBounds[3], rightPlacement.boxBounds[3]);
  let logicalDiff = 0;
  for (let y = 0; y < maxH; y += 1) {
    for (let x = 0; x < maxW; x += 1) {
      if (
        logicalColorAt(authored, leftPlacement.bounds, x, y)
        !== logicalColorAt(authored, rightPlacement.bounds, x, y)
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

export function verifyFrameAgainstExpected(image, authored, expectedBounds, scale) {
  const bg = parseHexRgba(authored.background).u32;
  const childrenMeta = authored.children.map((child) => {
    const rect = expectedBounds[child.id];
    const x0 = Math.round(rect[0] * scale);
    const y0 = Math.round(rect[1] * scale);
    const x1 = Math.round((rect[0] + rect[2]) * scale);
    const y1 = Math.round((rect[1] + rect[3]) * scale);
    return {
      id: child.id,
      u32: parseHexRgba(child.color).u32,
      x0,
      y0,
      x1,
      y1,
      inside: 0,
      insideMatch: 0,
      outsideMatch: 0,
      minX: Infinity,
      minY: Infinity,
      maxX: -1,
      maxY: -1,
    };
  });

  let unexpectedPixels = 0;
  let firstUnexpected = null;
  const { width, height, data } = image;

  for (let py = 0; py < height; py += 1) {
    for (let px = 0; px < width; px += 1) {
      const idx = (py * width + px) * 4;
      const actual = data.readUInt32BE(idx);
      let expected = bg;
      for (const child of childrenMeta) {
        const inside = px >= child.x0 && px < child.x1 && py >= child.y0 && py < child.y1;
        const matches = actual === child.u32;
        if (matches) {
          if (px < child.minX) child.minX = px;
          if (py < child.minY) child.minY = py;
          if (px > child.maxX) child.maxX = px;
          if (py > child.maxY) child.maxY = py;
        }
        if (inside) {
          expected = child.u32;
          child.inside += 1;
          if (matches) child.insideMatch += 1;
        } else if (matches) {
          child.outsideMatch += 1;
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
  for (const child of childrenMeta) {
    const measuredBox = child.maxX >= 0
      ? {
          x: child.minX,
          y: child.minY,
          width: child.maxX - child.minX + 1,
          height: child.maxY - child.minY + 1,
        }
      : null;
    const expectedBox = {
      x: child.x0,
      y: child.y0,
      width: child.x1 - child.x0,
      height: child.y1 - child.y0,
    };
    const boxMatches = measuredBox !== null
      && measuredBox.x === expectedBox.x
      && measuredBox.y === expectedBox.y
      && measuredBox.width === expectedBox.width
      && measuredBox.height === expectedBox.height;
    const agrees = child.inside > 0
      && child.insideMatch === child.inside
      && child.outsideMatch === 0
      && boxMatches;
    if (!agrees) allChildrenAgree = false;
    children[child.id] = {
      expectedDeviceBox: expectedBox,
      measuredDeviceBox: measuredBox,
      measuredLogicalBounds: measuredBox
        ? [measuredBox.x / scale, measuredBox.y / scale, measuredBox.width / scale, measuredBox.height / scale]
        : null,
      inside: child.inside,
      insideMatch: child.insideMatch,
      outsideMatch: child.outsideMatch,
      agrees,
    };
  }

  return {
    unexpectedPixels,
    firstUnexpected,
    allChildrenAgree,
    children,
  };
}

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function sha256Buffer(buffer) {
  return createHash('sha256').update(buffer).digest('hex');
}

function modeExpectedConfig(authored, mode) {
  const children = authored.children.map((child) => child.id);
  const flippedAxis = authored.axis === 'horizontal' ? 'vertical' : 'horizontal';
  if (mode === 'flipped') {
    return { axis: flippedAxis, children, spacing: authored.spacing, homogeneous: false };
  }
  if (mode === 'homogeneous-source' || mode === 'homogeneous-replayed') {
    return { axis: authored.axis, children, spacing: authored.spacing, homogeneous: true };
  }
  return { axis: authored.axis, children, spacing: authored.spacing, homogeneous: false };
}

export function scoreEvidence(rootDir, options = {}) {
  const authored = options.authored ?? readJson(options.authoredPath ?? join(here, 'authored.json'));
  const viewports = options.viewports ?? DEFAULT_VIEWPORTS;
  const scales = options.scales ?? DEFAULT_SCALES;
  const threshold = options.threshold ?? CHANNEL_THRESHOLD;
  const expectedChildren = authored.children.map((child) => child.id);
  const expectedFlippedAxis = authored.axis === 'horizontal' ? 'vertical' : 'horizontal';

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
          flipped: sha256Text(canonical(lowered.flipped)),
          homogeneousFact: sha256Text(canonical(lowered.homogeneousFact)),
          homogeneousDropped: sha256Text(canonical(lowered.homogeneousDropped)),
          homogeneousReplayed: sha256Text(canonical(lowered.homogeneousReplayed)),
          homogeneousCrossPlatformWeb: sha256Text(canonical(lowered.homogeneousCrossPlatformWeb)),
        };
        const opsOk = lowered.fact?.meaning === 'layout.axis'
          && lowered.fact?.source?.operation === 'Gtk.Box.orientation'
          && lowered.target?.operation === 'box-allocate'
          && lowered.repeat?.operation === 'box-allocate'
          && lowered.flipped?.operation === 'box-allocate'
          && lowered.homogeneousFact?.meaning === 'layout.axis'
          && lowered.homogeneousDropped?.operation === 'box-allocate'
          && lowered.homogeneousReplayed?.operation === 'box-allocate'
          && lowered.homogeneousCrossPlatformWeb?.operation === 'flex-layout';
        const expectedFields = { axis: authored.axis, children: expectedChildren, spacing: authored.spacing };
        const fieldsOk = canonical(lowered.target?.fields) === canonical(expectedFields)
          && canonical(lowered.repeat?.fields) === canonical(expectedFields)
          && canonical(lowered.flipped?.fields) === canonical({ ...expectedFields, axis: expectedFlippedAxis })
          && canonical(lowered.homogeneousDropped?.fields) === canonical(expectedFields)
          && canonical(lowered.homogeneousReplayed?.fields) === canonical(expectedFields);
        const diagnosticsOk = Array.isArray(lowered.fact?.diagnostics)
          && lowered.fact.diagnostics.length === 0
          && Array.isArray(lowered.target?.diagnostics)
          && lowered.target.diagnostics.length === 0
          && canonical(lowered.target?.platformFields) === '{}'
          && canonical(lowered.homogeneousFact?.source?.residual) === canonical({ homogeneous: true })
          && lowered.homogeneousFact?.diagnostics?.some((d) => d.code === 'platform-specific-field' && d.field === 'homogeneous')
          && canonical(lowered.homogeneousDropped?.platformFields) === '{}'
          && canonical(lowered.homogeneousReplayed?.platformFields) === canonical({ homogeneous: true })
          && canonical(lowered.homogeneousCrossPlatformWeb?.platformFields) === '{}'
          && lowered.homogeneousCrossPlatformWeb?.diagnostics?.some(
            (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_AXIS_LOSS,
          );
        const distinctOk = hashes.fact !== hashes.target
          && hashes.repeat === hashes.target
          && hashes.flipped !== hashes.target
          && hashes.flipped !== hashes.repeat
          && hashes.homogeneousDropped !== hashes.homogeneousReplayed;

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
          meta.liveBox?.axis !== cfg.axis
          || meta.liveBox?.spacing !== cfg.spacing
          || meta.liveBox?.homogeneous !== cfg.homogeneous
          || canonical(meta.liveBox?.children) !== canonical(cfg.children)
        ) {
          errors.push(`${mode}-live-box-mismatch`);
        }
        if (canonical(meta.boxBounds) !== canonical(expected.boxBounds)) {
          errors.push(`${mode}-box-bounds-mismatch`);
        }
        if (canonical(meta.bounds) !== canonical(expected.bounds)) {
          errors.push(`${mode}-child-bounds-mismatch`);
        }

        const pixelCheck = verifyFrameAgainstExpected(image, authored, expected.bounds, scale);
        if (pixelCheck.unexpectedPixels !== 0) {
          errors.push(`${mode}-unexpected-pixels-${pixelCheck.unexpectedPixels}`);
        }
        if (!pixelCheck.allChildrenAgree) {
          errors.push(`${mode}-pixel-box-mismatch`);
        }

        frames[mode] = { meta, hash, image, expected };
        rows.push({
          mode,
          sha256: hash,
          liveBox: meta.liveBox,
          expectedBoxBounds: expected.boxBounds,
          actualBoxBounds: meta.boxBounds,
          expectedBounds: expected.bounds,
          actualBounds: meta.bounds,
          unexpectedPixels: pixelCheck.unexpectedPixels,
          pixelBoxes: pixelCheck.children,
        });
      }

      const comparisons = {};
      if (ALL_MODES.every((mode) => Boolean(frames[mode]))) {
        const sourceVsTarget = diffFrames(frames.source.image, frames.target.image, threshold);
        const targetVsRepeat = diffFrames(frames.target.image, frames.repeat.image, threshold);
        const targetVsFlipped = diffFrames(frames.target.image, frames.flipped.image, threshold);
        const sourceVsFlipped = diffFrames(frames.source.image, frames.flipped.image, threshold);
        const homogeneousSourceVsDropped = diffFrames(
          frames['homogeneous-source'].image,
          frames['homogeneous-dropped'].image,
          threshold,
        );
        const homogeneousDroppedVsTarget = diffFrames(
          frames['homogeneous-dropped'].image,
          frames.target.image,
          threshold,
        );
        const homogeneousSourceVsReplayed = diffFrames(
          frames['homogeneous-source'].image,
          frames['homogeneous-replayed'].image,
          threshold,
        );

        const expectedFlipDiff = expectedDiffDevicePixels(
          authored,
          frames.target.expected,
          frames.flipped.expected,
          scale,
        );
        const expectedHomogeneousDiff = expectedDiffDevicePixels(
          authored,
          frames['homogeneous-source'].expected,
          frames['homogeneous-dropped'].expected,
          scale,
        );

        const exactSourceTargetSha256 = frames.source.hash === frames.target.hash;
        const exactTargetRepeatSha256 = frames.target.hash === frames.repeat.hash;
        const exactHomogeneousDroppedTargetSha256 = frames['homogeneous-dropped'].hash === frames.target.hash;
        const exactHomogeneousSourceReplayedSha256 = frames['homogeneous-source'].hash === frames['homogeneous-replayed'].hash;

        if (!exactSourceTargetSha256 || sourceVsTarget.overThreshold !== 0) {
          errors.push('source-target-pixel-mismatch');
        }
        if (!exactTargetRepeatSha256 || targetVsRepeat.overThreshold !== 0) {
          errors.push('target-repeat-drift');
        }
        if (
          frames.target.hash === frames.flipped.hash
          || !targetVsFlipped.nonzero
          || targetVsFlipped.overThreshold !== expectedFlipDiff
          || sourceVsFlipped.overThreshold !== expectedFlipDiff
        ) {
          errors.push('flipped-falsifier-diff-mismatch');
        }
        if (
          frames['homogeneous-source'].hash === frames['homogeneous-dropped'].hash
          || !homogeneousSourceVsDropped.nonzero
          || homogeneousSourceVsDropped.overThreshold !== expectedHomogeneousDiff
        ) {
          errors.push('homogeneous-loss-diff-mismatch');
        }
        if (!exactHomogeneousDroppedTargetSha256 || homogeneousDroppedVsTarget.overThreshold !== 0) {
          errors.push('homogeneous-dropped-target-mismatch');
        }
        if (!exactHomogeneousSourceReplayedSha256 || homogeneousSourceVsReplayed.overThreshold !== 0) {
          errors.push('homogeneous-replay-mismatch');
        }

        Object.assign(comparisons, {
          exactSourceTargetSha256,
          exactTargetRepeatSha256,
          exactHomogeneousDroppedTargetSha256,
          exactHomogeneousSourceReplayedSha256,
          expectedFlipDiffPixels: expectedFlipDiff,
          expectedHomogeneousDiffPixels: expectedHomogeneousDiff,
          sourceVsTarget,
          targetVsRepeat,
          targetVsFlipped,
          sourceVsFlipped,
          homogeneousSourceVsDropped,
          homogeneousDroppedVsTarget,
          homogeneousSourceVsReplayed,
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
