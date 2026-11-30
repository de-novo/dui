import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import { canonical, sha256Text } from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const CHANNEL_THRESHOLD = 20;
export const PINNED_GTK_VERSION = '4.24.1';
export const DEFAULT_VIEWPORTS = [
  [390, 844],
  [1440, 920],
];
export const DEFAULT_SCALES = [1, 2];

export function parseHexColor(text) {
  const match = /^#([0-9a-f]{6})$/i.exec(String(text ?? ''));
  if (!match) throw Error(`bad hex color: ${String(text)}`);
  return [
    Number.parseInt(match[1].slice(0, 2), 16),
    Number.parseInt(match[1].slice(2, 4), 16),
    Number.parseInt(match[1].slice(4, 6), 16),
  ];
}

function rgbDelta(data, index, rgb) {
  return Math.max(
    Math.abs(data[index] - rgb[0]),
    Math.abs(data[index + 1] - rgb[1]),
    Math.abs(data[index + 2] - rgb[2]),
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

export function measureAnchorInk(image, bounds, scale, anchorRgb, threshold = CHANNEL_THRESHOLD) {
  if (!Array.isArray(bounds) || bounds.length !== 4) {
    return {
      rect: null,
      inside: 0,
      insideMatch: 0,
      outsideMatch: 0,
      agrees: false,
    };
  }
  const x0 = Math.round(bounds[0] * scale);
  const y0 = Math.round(bounds[1] * scale);
  const x1 = Math.round((bounds[0] + bounds[2]) * scale);
  const y1 = Math.round((bounds[1] + bounds[3]) * scale);
  let inside = 0;
  let insideMatch = 0;
  let outsideMatch = 0;
  for (let y = 0; y < image.height; y += 1) {
    for (let x = 0; x < image.width; x += 1) {
      const insideRect = x >= x0 && x < x1 && y >= y0 && y < y1;
      const index = (y * image.width + x) * 4;
      const matches = image.data[index + 3] === 255 && rgbDelta(image.data, index, anchorRgb) <= threshold;
      if (insideRect) {
        inside += 1;
        if (matches) insideMatch += 1;
      } else if (matches) {
        outsideMatch += 1;
      }
    }
  }
  return {
    rect: { x: x0, y: y0, width: x1 - x0, height: y1 - y0 },
    inside,
    insideMatch,
    outsideMatch,
    agrees: inside > 0 && insideMatch === inside && outsideMatch === 0,
  };
}

export function measureInlineTextInk(
  image,
  bounds,
  scale,
  backgroundRgb,
  anchorRgb,
  threshold = CHANNEL_THRESHOLD,
) {
  if (!Array.isArray(bounds) || bounds.length !== 4) {
    return { leftInk: 0, rightInk: 0, totalTextInk: 0 };
  }
  const x0 = Math.round(bounds[0] * scale);
  const y0 = Math.round(bounds[1] * scale);
  const x1 = Math.round((bounds[0] + bounds[2]) * scale);
  const y1 = Math.round((bounds[1] + bounds[3]) * scale);
  let leftInk = 0;
  let rightInk = 0;
  let totalTextInk = 0;
  for (let y = 0; y < image.height; y += 1) {
    for (let x = 0; x < image.width; x += 1) {
      if (x >= x0 && x < x1 && y >= y0 && y < y1) continue;
      const index = (y * image.width + x) * 4;
      if (image.data[index + 3] === 0) continue;
      const isBg = rgbDelta(image.data, index, backgroundRgb) <= threshold;
      if (isBg) continue;
      const isAnchor = rgbDelta(image.data, index, anchorRgb) <= threshold;
      if (isAnchor) continue;
      totalTextInk += 1;
      if (x < x0) leftInk += 1;
      else if (x >= x1) rightInk += 1;
    }
  }
  return { leftInk, rightInk, totalTextInk };
}

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function sha256Buffer(buffer) {
  return createHash('sha256').update(buffer).digest('hex');
}

export function scoreEvidence(rootDir, options = {}) {
  const authored = options.authored ?? readJson(join(here, 'authored.json'));
  const viewports = options.viewports ?? DEFAULT_VIEWPORTS;
  const scales = options.scales ?? DEFAULT_SCALES;
  const threshold = options.threshold ?? CHANNEL_THRESHOLD;
  const widgetId = authored.widget.id;
  const anchorRgb = parseHexColor(authored.widget.color);
  const backgroundRgb = parseHexColor(authored.background);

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
        const factHash = sha256Text(canonical(lowered.fact));
        const targetHash = sha256Text(canonical(lowered.target));
        const repeatHash = sha256Text(canonical(lowered.repeat));
        const movedHash = sha256Text(canonical(lowered.moved));
        const opsOk = lowered.fact?.meaning === 'flow.inline'
          && lowered.target?.operation === 'text-child-anchor'
          && lowered.repeat?.operation === 'text-child-anchor'
          && lowered.moved?.operation === 'text-child-anchor';
        const distinctFromFact = factHash !== targetHash;
        const repeatMatchesTarget = repeatHash === targetHash;
        const targetRuns = lowered.target?.fields?.runs;
        const movedRuns = lowered.moved?.fields?.runs;
        const movedDiffersTarget = Array.isArray(targetRuns) && Array.isArray(movedRuns)
          && targetRuns.some((run, index) => run.kind === 'anchor' && index < targetRuns.length - 1)
          && canonical(movedRuns) === canonical([
            ...targetRuns.filter(run => run.kind !== 'anchor'),
            ...targetRuns.filter(run => run.kind === 'anchor'),
          ]);
        const movedDiffersRepeat = movedHash !== repeatHash;
        if (!opsOk) errors.push('bad-plan-operations');
        if (!distinctFromFact) errors.push('target-identical-to-fact');
        if (!repeatMatchesTarget) errors.push('repeat-plan-differs-from-target');
        if (!movedDiffersTarget || !movedDiffersRepeat) errors.push('moved-plan-identical-to-control');
        planCheck = {
          ok: opsOk && distinctFromFact && repeatMatchesTarget && movedDiffersTarget && movedDiffersRepeat,
          hashes: { fact: factHash, target: targetHash, repeat: repeatHash, moved: movedHash },
        };
      }

      const frames = {};
      const rows = [];
      for (const mode of ['source', 'target', 'repeat', 'moved']) {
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

        if (meta.gtk !== PINNED_GTK_VERSION) errors.push(`${mode}-gtk-version-${String(meta.gtk)}`);
        if (hash !== meta.capture?.sha256) errors.push(`${mode}-sha256-mismatch`);
        if (image.width !== width * scale || image.height !== height * scale) {
          errors.push(`${mode}-texture-dimensions`);
        }

        const bounds = meta.bounds?.[widgetId] ?? null;
        const sizeOk = Array.isArray(bounds)
          && bounds.length === 4
          && Math.round(bounds[2]) === authored.widget.width
          && Math.round(bounds[3]) === authored.widget.height;
        if (!sizeOk) errors.push(`${mode}-anchor-size`);

        const anchorInk = measureAnchorInk(image, bounds, scale, anchorRgb, threshold);
        if (!anchorInk.agrees) errors.push(`${mode}-anchor-ink`);

        const textInk = measureInlineTextInk(image, bounds, scale, backgroundRgb, anchorRgb, threshold);
        if (mode === 'moved') {
          if (textInk.leftInk <= 0 || textInk.rightInk !== 0) errors.push('moved-text-flanking');
        } else if (textInk.leftInk <= 0 || textInk.rightInk <= 0) {
          errors.push(`${mode}-text-flanking`);
        }

        frames[mode] = { meta, hash, image, bounds, anchorInk, textInk };
        rows.push({
          mode,
          sha256: hash,
          anchorOffset: meta.anchorOffset ?? null,
          anchorBounds: bounds,
          anchorInk,
          textInk,
        });
      }

      let comparisons = null;
      if (frames.source && frames.target && frames.repeat && frames.moved) {
        const sourceVsTarget = diffFrames(frames.source.image, frames.target.image, threshold);
        const targetVsRepeat = diffFrames(frames.target.image, frames.repeat.image, threshold);
        const targetVsMoved = diffFrames(frames.target.image, frames.moved.image, threshold);
        const sourceVsMoved = diffFrames(frames.source.image, frames.moved.image, threshold);

        const offsetsMatch = frames.source.meta.anchorOffset === frames.target.meta.anchorOffset
          && frames.target.meta.anchorOffset === frames.repeat.meta.anchorOffset;
        const offsetMoved = frames.moved.meta.anchorOffset > frames.target.meta.anchorOffset;
        const movedX = frames.moved.bounds?.[0];
        const targetX = frames.target.bounds?.[0];
        const shiftX = Number.isFinite(movedX) && Number.isFinite(targetX) ? movedX - targetX : null;
        const boundsMovedRight = shiftX !== null && shiftX > 0;

        if (!offsetsMatch) errors.push('control-anchor-offset-mismatch');
        if (!offsetMoved) errors.push('moved-anchor-offset-not-shifted');
        if (!boundsMovedRight) errors.push('moved-anchor-x-not-shifted');
        if (!sourceVsTarget.ok || sourceVsTarget.overThreshold !== 0) errors.push('source-target-pixel-diff');
        if (!targetVsRepeat.ok || targetVsRepeat.overThreshold !== 0 || frames.target.hash !== frames.repeat.hash) {
          errors.push('repeat-instability');
        }
        if (!targetVsMoved.ok || !targetVsMoved.nonzero) errors.push('moved-falsifier-zero-diff');
        if (!sourceVsMoved.ok || !sourceVsMoved.nonzero) errors.push('source-moved-zero-diff');

        comparisons = {
          exactSourceTargetSha256: frames.source.hash === frames.target.hash,
          exactTargetRepeatSha256: frames.target.hash === frames.repeat.hash,
          offsetsMatch,
          offsetMoved,
          boundsMovedRight,
          anchorShiftLogicalX: shiftX,
          sourceVsTarget,
          targetVsRepeat,
          targetVsMoved,
          sourceVsMoved,
        };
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
  return {
    ok,
    meaning: 'flow.inline',
    sourceOperation: 'Gtk.TextView.anchor',
    targetOperation: 'text-child-anchor',
    gtk: PINNED_GTK_VERSION,
    threshold,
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
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const rootDir = process.argv[2];
  if (!rootDir) {
    throw Error('usage: node score.mjs <evidence-dir>');
  }
  const report = scoreEvidence(rootDir);
  writeFileSync(join(rootDir, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(JSON.stringify({
    ok: report.ok,
    gtk: report.gtk,
    cases: report.cases.map((entry) => ({
      case: `${entry.width}-${entry.scale}`,
      ok: entry.ok,
      errors: entry.errors,
      movedPixels: entry.comparisons?.targetVsMoved?.overThreshold ?? null,
      repeatPixels: entry.comparisons?.targetVsRepeat?.overThreshold ?? null,
    })),
    scoredFrames: report.limits.scoredFrames,
    scoredSampleCount: report.limits.scoredSampleCount,
  }));
  if (!report.ok) process.exitCode = 1;
}
