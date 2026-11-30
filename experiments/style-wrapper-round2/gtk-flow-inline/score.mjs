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

export function normalizeRect(rect) {
  if (!Array.isArray(rect) || rect.length !== 4) return null;
  const [x, y, w, h] = rect;
  const x0 = Math.min(x, x + w);
  const x1 = Math.max(x, x + w);
  const y0 = Math.min(y, y + h);
  const y1 = Math.max(y, y + h);
  return [x0, y0, x1 - x0, y1 - y0];
}

export function measureAnchorInk(image, bounds, scale, anchorRgb, threshold = CHANNEL_THRESHOLD) {
  if (!Array.isArray(bounds) || bounds.length !== 4) {
    return {
      rect: null,
      measuredBox: null,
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
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -1;
  let maxY = -1;
  for (let y = 0; y < image.height; y += 1) {
    for (let x = 0; x < image.width; x += 1) {
      const insideRect = x >= x0 && x < x1 && y >= y0 && y < y1;
      const index = (y * image.width + x) * 4;
      const matches = image.data[index + 3] === 255 && rgbDelta(image.data, index, anchorRgb) <= threshold;
      if (matches) {
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
      }
      if (insideRect) {
        inside += 1;
        if (matches) insideMatch += 1;
      } else if (matches) {
        outsideMatch += 1;
      }
    }
  }
  const measuredBox = maxX >= 0
    ? { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 }
    : null;
  return {
    rect: { x: x0, y: y0, width: x1 - x0, height: y1 - y0 },
    measuredBox,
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
    return { leftInk: 0, rightInk: 0, totalTextInk: 0, leftInkBox: null, rightInkBox: null };
  }
  const x0 = Math.round(bounds[0] * scale);
  const y0 = Math.round(bounds[1] * scale);
  const x1 = Math.round((bounds[0] + bounds[2]) * scale);
  const y1 = Math.round((bounds[1] + bounds[3]) * scale);
  let leftInk = 0;
  let rightInk = 0;
  let totalTextInk = 0;
  let lMinX = Infinity;
  let lMinY = Infinity;
  let lMaxX = -1;
  let lMaxY = -1;
  let rMinX = Infinity;
  let rMinY = Infinity;
  let rMaxX = -1;
  let rMaxY = -1;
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
      if (x < x0) {
        leftInk += 1;
        if (x < lMinX) lMinX = x;
        if (y < lMinY) lMinY = y;
        if (x > lMaxX) lMaxX = x;
        if (y > lMaxY) lMaxY = y;
      } else if (x >= x1) {
        rightInk += 1;
        if (x < rMinX) rMinX = x;
        if (y < rMinY) rMinY = y;
        if (x > rMaxX) rMaxX = x;
        if (y > rMaxY) rMaxY = y;
      }
    }
  }
  const leftInkBox = leftInk > 0
    ? { x: lMinX, y: lMinY, width: lMaxX - lMinX + 1, height: lMaxY - lMinY + 1 }
    : null;
  const rightInkBox = rightInk > 0
    ? { x: rMinX, y: rMinY, width: rMaxX - rMinX + 1, height: rMaxY - rMinY + 1 }
    : null;
  return { leftInk, rightInk, totalTextInk, leftInkBox, rightInkBox };
}

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function sha256Buffer(buffer) {
  return createHash('sha256').update(buffer).digest('hex');
}

function intervalsOverlap(aMin, aMax, bMin, bMax) {
  return aMin < bMax && bMin < aMax;
}

function coalesceAdjacentTextRuns(runs) {
  if (!Array.isArray(runs)) return [];
  const merged = [];
  for (const run of runs) {
    if (run.kind === 'text' && merged.length > 0 && merged[merged.length - 1].kind === 'text') {
      merged[merged.length - 1] = {
        kind: 'text',
        text: merged[merged.length - 1].text + run.text,
      };
    } else {
      merged.push(structuredClone(run));
    }
  }
  return merged;
}

function checkVisualOrder(meta, mode, expectedDirection, textInk, anchorInk, scale, errors) {
  const visualOrder = meta.measuredVisualOrder;
  const runBounds = meta.runVisualBounds;
  const expectedLength = mode === 'moved' ? 2 : 3;
  if (!Array.isArray(visualOrder) || !Array.isArray(runBounds) || visualOrder.length !== expectedLength) {
    errors.push(`${mode}-missing-visual-order`);
    return null;
  }
  const expectedRunIndices = expectedDirection === 'rtl'
    ? (mode === 'moved' ? [1, 0] : [2, 1, 0])
    : (mode === 'moved' ? [0, 1] : [0, 1, 2]);
  const expectedKinds = expectedDirection === 'rtl'
    ? (mode === 'moved' ? ['anchor', 'text'] : ['text', 'anchor', 'text'])
    : (mode === 'moved' ? ['text', 'anchor'] : ['text', 'anchor', 'text']);
  const actualRunIndices = visualOrder.map((entry) => entry.runIndex);
  const actualKinds = visualOrder.map((entry) => entry.kind);
  const indicesOk = canonical(actualRunIndices) === canonical(expectedRunIndices);
  const kindsOk = canonical(actualKinds) === canonical(expectedKinds);
  const monotonicX = visualOrder.every((entry, idx) => (
    Number.isFinite(entry.xMin)
    && Number.isFinite(entry.xMax)
    && entry.xMax >= entry.xMin
    && (idx === 0 || (visualOrder[idx - 1].xMin < entry.xMin && visualOrder[idx - 1].xMax <= entry.xMin))
  ));
  if (!indicesOk || !kindsOk || !monotonicX) {
    errors.push(`${mode}-visual-order-mismatch`);
  }

  let intraRunOrdersOk = true;
  if (expectedDirection === 'rtl') {
    for (const run of runBounds) {
      if (run.kind !== 'text') continue;
      const strongRtl = run.strongCharCount > 0
        && Array.isArray(run.strongBidiClasses)
        && run.strongBidiClasses.length > 0
        && run.strongBidiClasses.every((cls) => cls === 'R' || cls === 'AL');
      if (!strongRtl || run.intraRunOrder !== 'rtl') {
        intraRunOrdersOk = false;
      }
    }
    if (!intraRunOrdersOk) {
      errors.push(`${mode}-intra-run-order-mismatch`);
    }
  }

  let pixelOrderAgrees = true;
  const anchorBox = anchorInk.measuredBox;
  if (anchorBox) {
    if (mode === 'moved') {
      if (expectedDirection === 'rtl') {
        const textRun = visualOrder[1];
        pixelOrderAgrees = textInk.leftInkBox === null
          && textInk.rightInkBox !== null
          && textInk.rightInkBox.x >= anchorBox.x + anchorBox.width
          && intervalsOverlap(
            textInk.rightInkBox.x,
            textInk.rightInkBox.x + textInk.rightInkBox.width,
            textRun.xMin * scale,
            textRun.xMax * scale,
          );
      } else {
        const textRun = visualOrder[0];
        pixelOrderAgrees = textInk.rightInkBox === null
          && textInk.leftInkBox !== null
          && textInk.leftInkBox.x + textInk.leftInkBox.width <= anchorBox.x
          && intervalsOverlap(
            textInk.leftInkBox.x,
            textInk.leftInkBox.x + textInk.leftInkBox.width,
            textRun.xMin * scale,
            textRun.xMax * scale,
          );
      }
    } else {
      const leftRun = visualOrder[0];
      const rightRun = visualOrder[2];
      pixelOrderAgrees = textInk.leftInkBox !== null
        && textInk.rightInkBox !== null
        && textInk.leftInkBox.x + textInk.leftInkBox.width <= anchorBox.x
        && textInk.rightInkBox.x >= anchorBox.x + anchorBox.width
        && intervalsOverlap(
          textInk.leftInkBox.x,
          textInk.leftInkBox.x + textInk.leftInkBox.width,
          leftRun.xMin * scale,
          leftRun.xMax * scale,
        )
        && intervalsOverlap(
          textInk.rightInkBox.x,
          textInk.rightInkBox.x + textInk.rightInkBox.width,
          rightRun.xMin * scale,
          rightRun.xMax * scale,
        );
    }
    if (!pixelOrderAgrees) {
      errors.push(`${mode}-pixel-visual-order-mismatch`);
    }
  }

  return {
    indicesOk,
    kindsOk,
    monotonicX,
    intraRunOrdersOk,
    pixelOrderAgrees,
    visualOrder,
  };
}

export function scoreEvidence(rootDir, options = {}) {
  const authored = options.authored ?? readJson(options.authoredPath ?? join(here, 'authored.json'));
  const viewports = options.viewports ?? DEFAULT_VIEWPORTS;
  const scales = options.scales ?? DEFAULT_SCALES;
  const threshold = options.threshold ?? CHANNEL_THRESHOLD;
  const expectedDirection = authored.direction;
  const strictDirectionEvidence = options.strictDirectionEvidence ?? (expectedDirection === 'rtl');
  const expectedShiftSign = expectedDirection === 'rtl' ? -1 : 1;
  const widgetId = authored.widget.id;
  const anchorRgb = parseHexColor(authored.widget.color);
  const backgroundRgb = parseHexColor(authored.background);
  const expectedSourceRuns = authored.insertions.map((entry) => (
    entry.type === 'text'
      ? { kind: 'text', text: entry.text }
      : { kind: 'anchor', widget: entry.widgetId }
  ));

  const cases = [];
  let scoredSampleCount = 0;
  let scoredFrames = 0;

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const dir = join(rootDir, `${width}-${scale}`);
      const errors = [];
      const loweredPath = join(dir, 'lowered.json');
      let planCheck = { ok: false };
      let lowered = null;

      if (!existsSync(loweredPath)) {
        errors.push('missing-lowered-json');
      } else {
        lowered = readJson(loweredPath);
        const factHash = sha256Text(canonical(lowered.fact));
        const targetHash = sha256Text(canonical(lowered.target));
        const repeatHash = sha256Text(canonical(lowered.repeat));
        const movedHash = sha256Text(canonical(lowered.moved));
        const opsOk = lowered.fact?.meaning === 'flow.inline'
          && lowered.target?.operation === 'text-child-anchor'
          && lowered.repeat?.operation === 'text-child-anchor'
          && lowered.moved?.operation === 'text-child-anchor';
        const directionOk = lowered.fact?.fields?.direction === expectedDirection
          && lowered.target?.fields?.direction === expectedDirection
          && lowered.repeat?.fields?.direction === expectedDirection
          && lowered.moved?.fields?.direction === expectedDirection;
        const distinctFromFact = factHash !== targetHash;
        const repeatMatchesTarget = repeatHash === targetHash;
        const targetRuns = lowered.target?.fields?.runs;
        const movedRuns = lowered.moved?.fields?.runs;
        const sourceRunsMatch = !strictDirectionEvidence
          || canonical(lowered.fact?.fields?.runs) === canonical(expectedSourceRuns);
        const movedDiffersTarget = Array.isArray(targetRuns) && Array.isArray(movedRuns)
          && targetRuns.some((run, index) => run.kind === 'anchor' && index < targetRuns.length - 1)
          && canonical(movedRuns) === canonical([
            ...targetRuns.filter(run => run.kind !== 'anchor'),
            ...targetRuns.filter(run => run.kind === 'anchor'),
          ]);
        const movedDiffersRepeat = movedHash !== repeatHash;
        if (!opsOk) errors.push('bad-plan-operations');
        if (!directionOk) errors.push('bad-plan-direction');
        if (!sourceRunsMatch) errors.push('source-runs-mismatch');
        if (!distinctFromFact) errors.push('target-identical-to-fact');
        if (!repeatMatchesTarget) errors.push('repeat-plan-differs-from-target');
        if (!movedDiffersTarget || !movedDiffersRepeat) errors.push('moved-plan-identical-to-control');
        planCheck = {
          ok: opsOk && directionOk && sourceRunsMatch && distinctFromFact && repeatMatchesTarget
            && movedDiffersTarget && movedDiffersRepeat,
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
        if (meta.direction !== expectedDirection) errors.push(`${mode}-direction-mismatch`);
        if (hash !== meta.capture?.sha256) errors.push(`${mode}-sha256-mismatch`);
        if (image.width !== width * scale || image.height !== height * scale) {
          errors.push(`${mode}-texture-dimensions`);
        }

        const expectedRuns = lowered
          ? coalesceAdjacentTextRuns(mode === 'moved' ? lowered.moved?.fields?.runs : lowered.target?.fields?.runs)
          : null;
        if (strictDirectionEvidence || meta.liveRuns !== undefined) {
          if (!Array.isArray(meta.liveRuns) || (expectedRuns && canonical(meta.liveRuns) !== canonical(expectedRuns))) {
            errors.push(`${mode}-live-runs-mismatch`);
          }
        }
        if (strictDirectionEvidence || meta.bufferText !== undefined) {
          if (typeof meta.bufferText !== 'string' || meta.bufferText[meta.anchorOffset] !== '\ufffc') {
            errors.push(`${mode}-live-buffer-mismatch`);
          }
        }
        if (strictDirectionEvidence || meta.directionInfo !== undefined) {
          const info = meta.directionInfo;
          if (!info || info.widgetDirection !== expectedDirection) {
            errors.push(`${mode}-widget-direction-mismatch`);
          }
          if (!info || info.pangoContextBaseDir !== expectedDirection) {
            errors.push(`${mode}-pango-context-dir-mismatch`);
          }
          if (expectedDirection === 'rtl') {
            if (!info || info.bufferStrongBaseDir !== 'rtl') {
              errors.push(`${mode}-buffer-strong-dir-mismatch`);
            }
            if (!info || info.pangoResolvedDir !== 'rtl') {
              errors.push(`${mode}-pango-resolved-dir-mismatch`);
            }
          }
          if (!info || info.pangoUnknownGlyphs !== 0) {
            errors.push(`${mode}-pango-unknown-glyphs`);
          }
        }

        const bounds = meta.bounds?.[widgetId] ?? null;
        const sizeOk = Array.isArray(bounds)
          && bounds.length === 4
          && Math.round(bounds[2]) === authored.widget.width
          && Math.round(bounds[3]) === authored.widget.height;
        if (!sizeOk) errors.push(`${mode}-anchor-size`);

        const iterNormalized = normalizeRect(meta.iterWindowLocation ?? meta.iterLocation);
        let iterBoundsDelta = null;
        if (strictDirectionEvidence || meta.iterLocation !== undefined) {
          if (!iterNormalized || !Array.isArray(bounds) || bounds.length !== 4) {
            errors.push(`${mode}-iter-bounds-mismatch`);
          } else {
            iterBoundsDelta = [
              iterNormalized[0] - bounds[0],
              iterNormalized[1] - bounds[1],
              iterNormalized[2] - bounds[2],
              iterNormalized[3] - bounds[3],
            ];
            if (iterBoundsDelta.some((delta) => delta !== 0)) {
              errors.push(`${mode}-iter-bounds-mismatch`);
            }
          }
        }

        const anchorInk = measureAnchorInk(image, bounds, scale, anchorRgb, threshold);
        if (!anchorInk.agrees) errors.push(`${mode}-anchor-ink`);

        const textInk = measureInlineTextInk(image, bounds, scale, backgroundRgb, anchorRgb, threshold);
        if (mode === 'moved') {
          if (expectedDirection === 'rtl') {
            if (textInk.leftInk !== 0 || textInk.rightInk <= 0) errors.push('moved-text-flanking');
          } else if (textInk.leftInk <= 0 || textInk.rightInk !== 0) {
            errors.push('moved-text-flanking');
          }
        } else if (textInk.leftInk <= 0 || textInk.rightInk <= 0) {
          errors.push(`${mode}-text-flanking`);
        }

        const visualCheck = (strictDirectionEvidence || meta.measuredVisualOrder !== undefined)
          ? checkVisualOrder(meta, mode, expectedDirection, textInk, anchorInk, scale, errors)
          : null;

        frames[mode] = { meta, hash, image, bounds, iterNormalized, anchorInk, textInk, visualCheck };
        rows.push({
          mode,
          sha256: hash,
          direction: meta.direction ?? null,
          directionInfo: meta.directionInfo ?? null,
          bufferText: meta.bufferText ?? null,
          anchorOffset: meta.anchorOffset ?? null,
          iterLocation: meta.iterLocation ?? null,
          iterWindowLocation: meta.iterWindowLocation ?? null,
          iterNormalized,
          iterBoundsDelta,
          anchorBounds: bounds,
          anchorInk,
          textInk,
          measuredVisualOrder: meta.measuredVisualOrder ?? null,
          visualCheck,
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
        const boundsMovedLeft = shiftX !== null && shiftX < 0;
        const boundsMovedExpected = shiftX !== null && shiftX * expectedShiftSign > 0;

        const pixelMovedX = frames.moved.anchorInk.measuredBox?.x;
        const pixelTargetX = frames.target.anchorInk.measuredBox?.x;
        const pixelAnchorShiftLogicalX = Number.isFinite(pixelMovedX) && Number.isFinite(pixelTargetX)
          ? (pixelMovedX - pixelTargetX) / scale
          : null;
        const pixelMovedExpected = pixelAnchorShiftLogicalX !== null
          && pixelAnchorShiftLogicalX * expectedShiftSign > 0;

        const iterMovedX = frames.moved.iterNormalized?.[0];
        const iterTargetX = frames.target.iterNormalized?.[0];
        const iterAnchorShiftLogicalX = Number.isFinite(iterMovedX) && Number.isFinite(iterTargetX)
          ? iterMovedX - iterTargetX
          : null;
        const iterMovedExpected = iterAnchorShiftLogicalX === null
          ? null
          : iterAnchorShiftLogicalX * expectedShiftSign > 0;

        const movedDirectionVerifiedIndependently = boundsMovedExpected
          && pixelMovedExpected
          && pixelAnchorShiftLogicalX === shiftX
          && (iterMovedExpected === null || (iterMovedExpected && iterAnchorShiftLogicalX === shiftX));

        if (!offsetsMatch) errors.push('control-anchor-offset-mismatch');
        if (!offsetMoved) errors.push('moved-anchor-offset-not-shifted');
        if (!boundsMovedExpected) errors.push('moved-anchor-x-not-shifted');
        if (!pixelMovedExpected || pixelAnchorShiftLogicalX !== shiftX) {
          errors.push('moved-anchor-pixel-shift-mismatch');
        }
        if (strictDirectionEvidence && (iterMovedExpected !== true || iterAnchorShiftLogicalX !== shiftX)) {
          errors.push('moved-anchor-iter-shift-mismatch');
        }
        if (!sourceVsTarget.ok || sourceVsTarget.overThreshold !== 0) errors.push('source-target-pixel-diff');
        if (!targetVsRepeat.ok || targetVsRepeat.overThreshold !== 0 || frames.target.hash !== frames.repeat.hash) {
          errors.push('repeat-instability');
        }
        if (!targetVsMoved.ok || !targetVsMoved.nonzero) errors.push('moved-falsifier-zero-diff');
        if (!sourceVsMoved.ok || !sourceVsMoved.nonzero) errors.push('source-moved-zero-diff');

        comparisons = {
          direction: expectedDirection,
          expectedShiftDirection: expectedDirection === 'rtl' ? 'left' : 'right',
          exactSourceTargetSha256: frames.source.hash === frames.target.hash,
          exactTargetRepeatSha256: frames.target.hash === frames.repeat.hash,
          offsetsMatch,
          offsetMoved,
          boundsMovedRight,
          boundsMovedLeft,
          boundsMovedExpected,
          anchorShiftLogicalX: shiftX,
          pixelAnchorShiftLogicalX,
          iterAnchorShiftLogicalX,
          movedDirectionVerifiedIndependently,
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
    direction: expectedDirection,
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
  const args = process.argv.slice(2);
  let authoredPath;
  const authoredIdx = args.indexOf('--authored');
  if (authoredIdx >= 0) {
    authoredPath = args[authoredIdx + 1];
    if (!authoredPath) throw Error('missing value for --authored');
    args.splice(authoredIdx, 2);
  }
  const rootDir = args[0];
  if (!authoredPath && args[1]) authoredPath = args[1];
  if (!rootDir) {
    throw Error('usage: node score.mjs <evidence-dir> [--authored <authored-json>]');
  }
  const report = scoreEvidence(rootDir, authoredPath ? { authoredPath } : {});
  writeFileSync(join(rootDir, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(JSON.stringify({
    ok: report.ok,
    direction: report.direction,
    gtk: report.gtk,
    cases: report.cases.map((entry) => ({
      case: `${entry.width}-${entry.scale}`,
      ok: entry.ok,
      errors: entry.errors,
      anchorShiftLogicalX: entry.comparisons?.anchorShiftLogicalX ?? null,
      movedPixels: entry.comparisons?.targetVsMoved?.overThreshold ?? null,
      repeatPixels: entry.comparisons?.targetVsRepeat?.overThreshold ?? null,
    })),
    scoredFrames: report.limits.scoredFrames,
    scoredSampleCount: report.limits.scoredSampleCount,
  }));
  if (!report.ok) process.exitCode = 1;
}
