import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { PNG } from 'pngjs';
import { canonical, sha256Text } from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
export const CHANNEL_THRESHOLD = 20;
export const VIEWPORTS = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

export function encodePng(width, height, rgba) {
  if (rgba.length !== width * height * 4) throw Error('rgba length');
  return PNG.sync.write({ width, height, data: rgba });
}

export function decodePng(buffer) {
  const { width, height, data } = PNG.sync.read(buffer);
  return { width, height, rgba: data };
}

export function parseColor(text) {
  const match = /^#([0-9a-f]{6})$/i.exec(text);
  if (!match) throw Error(`bad color ${text}`);
  return [
    Number.parseInt(match[1].slice(0, 2), 16),
    Number.parseInt(match[1].slice(2, 4), 16),
    Number.parseInt(match[1].slice(4, 6), 16),
  ];
}

function channelDelta(rgba, index, color) {
  return Math.max(
    Math.abs(rgba[index] - color[0]),
    Math.abs(rgba[index + 1] - color[1]),
    Math.abs(rgba[index + 2] - color[2]),
  );
}

export function compareRgba(left, right, threshold = CHANNEL_THRESHOLD) {
  if (left.width !== right.width || left.height !== right.height) {
    return {
      ok: false,
      code: 'size-mismatch',
      left: { width: left.width, height: left.height },
      right: { width: right.width, height: right.height },
    };
  }
  const sampleCount = left.width * left.height;
  let overThreshold = 0;
  let maxChannel = 0;
  for (let pixel = 0; pixel < sampleCount; pixel += 1) {
    const index = pixel * 4;
    const delta = Math.max(
      Math.abs(left.rgba[index] - right.rgba[index]),
      Math.abs(left.rgba[index + 1] - right.rgba[index + 1]),
      Math.abs(left.rgba[index + 2] - right.rgba[index + 2]),
    );
    if (delta > maxChannel) maxChannel = delta;
    if (delta > threshold) overThreshold += 1;
  }
  return { ok: true, sampleCount, overThreshold, maxChannel, threshold };
}

export function allocationInk(frame, children, threshold = CHANNEL_THRESHOLD) {
  const rows = [];
  for (const child of children) {
    const color = parseColor(child.color);
    const rect = child.allocation;
    const scaleX = frame.width / frame.logicalWidth;
    const scaleY = frame.height / frame.logicalHeight;
    const x0 = Math.round(rect.x * scaleX);
    const y0 = Math.round(rect.y * scaleY);
    const x1 = Math.round((rect.x + rect.width) * scaleX);
    const y1 = Math.round((rect.y + rect.height) * scaleY);
    let inside = 0;
    let insideMatch = 0;
    let outsideMatch = 0;
    for (let y = 0; y < frame.height; y += 1) {
      for (let x = 0; x < frame.width; x += 1) {
        const insideRect = x >= x0 && x < x1 && y >= y0 && y < y1;
        const delta = channelDelta(frame.rgba, (y * frame.width + x) * 4, color);
        if (insideRect) {
          inside += 1;
          if (delta <= threshold) insideMatch += 1;
        } else if (delta <= threshold) outsideMatch += 1;
      }
    }
    rows.push({
      id: child.id,
      rect: { x: x0, y: y0, width: x1 - x0, height: y1 - y0 },
      inside,
      insideMatch,
      outsideMatch,
      agrees: inside > 0 && insideMatch === inside && outsideMatch === 0,
    });
  }
  return rows;
}

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function frameFromFile(path, logicalWidth, logicalHeight) {
  const decoded = decodePng(readFileSync(path));
  return { ...decoded, logicalWidth, logicalHeight, path };
}

export function scoreEvidence(evidence) {
  const target = readJson(join(evidence, 'target-fixture.json'));
  const changed = readJson(join(evidence, 'changed-fixture.json'));
  const targetHash = sha256Text(canonical(target));
  const changedHash = sha256Text(canonical(changed));
  if (targetHash === changedHash) {
    return { ok: false, code: 'identical-source-to-itself', targetHash, changedHash };
  }
  const scales = [];
  let scoredSampleCount = 0;
  let scoredFrames = 0;
  for (const scale of [1, 2]) {
    const path = join(evidence, `scale-${scale}.json`);
    if (!existsSync(path)) {
      scales.push({ scale, supported: false, reason: 'no observation file' });
      continue;
    }
    const observation = readJson(path);
    if (!observation.supported) {
      scales.push({
        scale,
        supported: false,
        reason: observation.reason ?? 'scale factor was not obtained',
        gtk: observation.gtk ?? null,
        scaleFactor: observation.scaleFactor ?? null,
      });
      continue;
    }
    const viewports = [];
    for (const viewport of observation.viewports) {
      const logical = { width: viewport.width, height: viewport.height };
      const logicalSize = viewport.obtained?.target ?? logical;
      const targetFrame = frameFromFile(join(evidence, viewport.arms.target.png), logicalSize.width, logicalSize.height);
      const changedFrame = frameFromFile(join(evidence, viewport.arms.changed.png), logicalSize.width, logicalSize.height);
      const repeatFrame = frameFromFile(join(evidence, viewport.arms.target.repeatPng), logicalSize.width, logicalSize.height);
      const diff = compareRgba(targetFrame, changedFrame);
      const repeat = compareRgba(targetFrame, repeatFrame);
      const ink = allocationInk(targetFrame, viewport.arms.target.children);
      const changedInk = allocationInk(changedFrame, viewport.arms.changed.children);
      const span = viewport.arms.target.children.find((child) => child.id === 'span');
      const spanChanged = viewport.arms.changed.children.find((child) => child.id === 'span');
      scoredSampleCount += diff.sampleCount ?? 0;
      scoredFrames += 1;
      viewports.push({
        ...logical,
        texture: { width: targetFrame.width, height: targetFrame.height },
        sampleCount: diff.sampleCount,
        overThreshold: diff.overThreshold,
        maxChannel: diff.maxChannel,
        repeatSampleCount: repeat.sampleCount,
        repeatOverThreshold: repeat.overThreshold,
        repeatMaxChannel: repeat.maxChannel,
        spanAllocation: { target: span?.allocation ?? null, changed: spanChanged?.allocation ?? null },
        allocationWidthDiffers: (span?.allocation?.width ?? 0) !== (spanChanged?.allocation?.width ?? 0),
        ink,
        changedInk,
      });
    }
    scales.push({
      scale,
      supported: true,
      gtk: observation.gtk,
      backend: observation.backend,
      scaleFactor: observation.scaleFactor,
      renderer: observation.renderer ?? null,
      viewports,
    });
  }
  const gtkVersion = scales.find((scale) => scale.gtk)?.gtk?.version ?? null;
  const supported = scales.filter((scale) => scale.supported);
  const nonzero = supported.every((scale) => scale.viewports.every((viewport) => viewport.overThreshold > 0));
  const stable = supported.every((scale) => scale.viewports.every((viewport) => viewport.repeatOverThreshold === 0));
  const widthsDiffer = supported.every((scale) => scale.viewports.every((viewport) => viewport.allocationWidthDiffers));
  const inkAgrees = supported.every((scale) => scale.viewports.every((viewport) => (
    viewport.ink.every((row) => row.agrees) && viewport.changedInk.every((row) => row.agrees)
  )));
  const complete = supported.length === 2 && supported.every((observation) =>
    observation.scaleFactor === observation.scale &&
    observation.gtk?.version === gtkVersion &&
    observation.viewports.length === VIEWPORTS.length &&
    VIEWPORTS.every(({ width, height }) => observation.viewports.some((frame) =>
      frame.width === width && frame.height === height &&
      frame.texture.width === width * observation.scale &&
      frame.texture.height === height * observation.scale &&
      frame.sampleCount === width * height * observation.scale ** 2
    ))
  );
  const pinned = gtkVersion === '4.24.1' && complete && nonzero && stable && widthsDiffer && inkAgrees;
  return {
    ok: complete && nonzero && stable && widthsDiffer && inkAgrees,
    code: targetHash === changedHash ? 'identical-source-to-itself' : 'span-change',
    threshold: CHANNEL_THRESHOLD,
    limits: {
      channelThreshold: CHANNEL_THRESHOLD,
      sample: 'full-frame',
      subsampleStride: null,
      viewports: VIEWPORTS,
      scalesRequested: [1, 2],
      repeatsPerArm: 1,
      scoredFrames,
      scoredSampleCount,
    },
    targetHash,
    changedHash,
    gtkVersion,
    role: gtkVersion === '4.24.1' ? 'pinned-4.24.1' : 'exploratory-baseline',
    pinned4241: pinned,
    nonzero,
    stable,
    widthsDiffer,
    inkAgrees,
    scales,
  };
}

export function writePlate(evidence, report) {
  const plates = [];
  for (const scale of report.scales) {
    if (!scale.supported) continue;
    const observation = readJson(join(evidence, `scale-${scale.scale}.json`));
    for (const viewport of observation.viewports) {
      const logicalW = 120;
      const logicalH = 48;
      const target = frameFromFile(join(evidence, viewport.arms.target.png), viewport.width, viewport.height);
      const changed = frameFromFile(join(evidence, viewport.arms.changed.png), viewport.width, viewport.height);
      const scaleX = target.width / viewport.width;
      const cropW = Math.round(logicalW * scaleX);
      const cropH = Math.round(logicalH * (target.height / viewport.height));
      const gap = 4;
      const plate = Buffer.alloc((cropW * 3 + gap * 2) * cropH * 4);
      plate.fill(255);
      const blit = (source, destinationX) => {
        for (let y = 0; y < cropH; y += 1) {
          for (let x = 0; x < cropW; x += 1) {
            const from = (y * source.width + x) * 4;
            const to = (y * (cropW * 3 + gap * 2) + destinationX + x) * 4;
            plate[to] = source.rgba[from];
            plate[to + 1] = source.rgba[from + 1];
            plate[to + 2] = source.rgba[from + 2];
            plate[to + 3] = 255;
          }
        }
      };
      blit(target, 0);
      blit(changed, cropW + gap);
      const diffX = (cropW + gap) * 2;
      for (let y = 0; y < cropH; y += 1) {
        for (let x = 0; x < cropW; x += 1) {
          const from = (y * target.width + x) * 4;
          const delta = Math.max(
            Math.abs(target.rgba[from] - changed.rgba[from]),
            Math.abs(target.rgba[from + 1] - changed.rgba[from + 1]),
            Math.abs(target.rgba[from + 2] - changed.rgba[from + 2]),
          );
          const to = (y * (cropW * 3 + gap * 2) + diffX + x) * 4;
          if (delta > CHANNEL_THRESHOLD) {
            plate[to] = 146;
            plate[to + 1] = 28;
            plate[to + 2] = 54;
          }
          plate[to + 3] = 255;
        }
      }
      const name = `plate-${viewport.width}-scale${scale.scale}.png`;
      writeFileSync(join(evidence, name), encodePng(cropW * 3 + gap * 2, cropH, plate));
      plates.push(name);
    }
  }
  return plates;
}

function sha256File(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const evidence = join(here, 'evidence');
  const report = scoreEvidence(evidence);
  if (report.ok) report.plates = writePlate(evidence, report);
  report.fixtureSha256 = {
    target: sha256File(join(evidence, 'target-fixture.json')),
    changed: sha256File(join(evidence, 'changed-fixture.json')),
  };
  mkdirSync(evidence, { recursive: true });
  writeFileSync(join(evidence, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(JSON.stringify({
    ok: report.ok,
    role: report.role,
    pinned4241: report.pinned4241,
    gtkVersion: report.gtkVersion,
    scoredSampleCount: report.limits.scoredSampleCount,
    nonzero: report.nonzero,
  }));
  if (!report.ok) process.exitCode = 1;
}
