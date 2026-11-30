import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import { canonical, GTK_TEXT_RUN_LOSS, lowerCase, sha256Text } from './lower.mjs';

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
  'text-changed',
  'font-size',
  'font-fallback',
  'language-changed',
  'direction-rtl-auto',
  'direction-rtl-explicit',
  'neutral-ltr-source',
  'neutral-ltr-target',
  'neutral-rtl',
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

export function analyzeFrameInk(image, backgroundHex, scale, threshold = CHANNEL_THRESHOLD) {
  const bg = parseHexRgba(backgroundHex).rgb;
  const { width, height, data } = image;
  let nonblankPixels = 0;
  let maxDelta = 0;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -1;
  let maxY = -1;
  let weightedX = 0;
  let weightedY = 0;
  let totalWeight = 0;

  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const idx = (y * width + x) * 4;
      const delta = Math.max(
        Math.abs(data[idx] - bg[0]),
        Math.abs(data[idx + 1] - bg[1]),
        Math.abs(data[idx + 2] - bg[2]),
        Math.abs(data[idx + 3] - 255),
      );
      if (delta > maxDelta) maxDelta = delta;
      if (delta > threshold) {
        nonblankPixels += 1;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
        weightedX += x * delta;
        weightedY += y * delta;
        totalWeight += delta;
      }
    }
  }

  const inkBoxDevice = nonblankPixels > 0
    ? [minX, minY, maxX - minX + 1, maxY - minY + 1]
    : null;
  const inkBoxLogical = inkBoxDevice
    ? inkBoxDevice.map((v) => Number((v / scale).toFixed(2)))
    : null;

  return {
    width,
    height,
    nonblankPixels,
    maxDelta,
    inkBoxDevice,
    inkBoxLogical,
    centroidLogical: totalWeight > 0
      ? [
        Number(((weightedX / totalWeight) / scale).toFixed(2)),
        Number(((weightedY / totalWeight) / scale).toFixed(2)),
      ]
      : null,
  };
}

export function expectedWindowInkBox(meta, scale) {
  const lb = meta?.labelBounds;
  const off = meta?.layout?.layoutOffsets;
  const ink = meta?.layout?.pixelExtents?.ink;
  if (!Array.isArray(lb) || !Array.isArray(off) || !Array.isArray(ink)) return null;
  const x0 = Math.round((lb[0] + off[0] + ink[0]) * scale);
  const y0 = Math.round((lb[1] + off[1] + ink[1]) * scale);
  const w = Math.round(ink[2] * scale);
  const h = Math.round(ink[3] * scale);
  return [x0, y0, w, h];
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

export function modeExpectedFields(mode, authored) {
  const basePrimary = structuredClone(authored.primary);
  const baseNeutral = structuredClone(authored.neutral);
  switch (mode) {
    case 'source':
    case 'target':
    case 'repeat':
      return { fields: basePrimary, autoDir: true, resolvedDirection: 'ltr', tokenOrder: authored.tokens.primary };
    case 'text-changed':
      return {
        fields: { ...basePrimary, text: authored.controls.textChanged.text },
        autoDir: true,
        resolvedDirection: 'ltr',
        tokenOrder: null,
      };
    case 'font-size':
      return {
        fields: {
          ...basePrimary,
          font: { ...basePrimary.font, size: authored.controls.fontSize.size },
        },
        autoDir: true,
        resolvedDirection: 'ltr',
        tokenOrder: authored.tokens.primary,
      };
    case 'font-fallback':
      return {
        fields: {
          ...basePrimary,
          font: { ...basePrimary.font, family: authored.controls.fontFallback.family },
        },
        autoDir: true,
        resolvedDirection: 'ltr',
        tokenOrder: authored.tokens.primary,
      };
    case 'language-changed':
      return {
        fields: { ...basePrimary, language: authored.controls.languageChanged.language },
        autoDir: true,
        resolvedDirection: 'ltr',
        tokenOrder: authored.tokens.primary,
      };
    case 'direction-rtl-auto':
      return {
        fields: { ...basePrimary, direction: authored.controls.directionRtl.direction },
        autoDir: true,
        resolvedDirection: 'ltr',
        tokenOrder: authored.tokens.primary,
      };
    case 'direction-rtl-explicit':
      return {
        fields: { ...basePrimary, direction: authored.controls.directionRtl.direction },
        autoDir: false,
        resolvedDirection: 'rtl',
        tokenOrder: [...authored.tokens.primary].reverse(),
      };
    case 'neutral-ltr-source':
    case 'neutral-ltr-target':
      return {
        fields: baseNeutral,
        autoDir: true,
        resolvedDirection: 'ltr',
        tokenOrder: authored.tokens.neutral,
      };
    case 'neutral-rtl':
      return {
        fields: { ...baseNeutral, direction: authored.controls.directionRtl.direction },
        autoDir: true,
        resolvedDirection: 'rtl',
        tokenOrder: [...authored.tokens.neutral].reverse(),
      };
    default:
      throw Error(`unknown mode: ${mode}`);
  }
}

function checkModeMetadata(mode, meta, image, pngSha256, authored, width, height, scale, threshold) {
  const errors = [];
  const expected = modeExpectedFields(mode, authored);
  const layout = meta?.layout;
  const requested = meta?.requested;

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
  if (requested?.fontSource !== 'pango-attr-font-desc') errors.push(`${mode}:font-source-not-attr`);
  if (requested?.languageSource !== 'pango-attr-language') errors.push(`${mode}:language-source-not-attr`);
  if (requested?.useMarkup !== false || requested?.useUnderline !== false) {
    errors.push(`${mode}:unexpected-markup-or-underline`);
  }
  if (requested?.contextFont?.size !== authored.presentation.contextFontSizePx) {
    errors.push(`${mode}:context-font-size-mismatch`);
  }
  if (requested?.contextFont?.size === expected.fields.font.size) {
    errors.push(`${mode}:context-font-not-distinct-from-requested`);
  }

  if (layout?.layoutSource !== 'gtk_label_get_layout') errors.push(`${mode}:layout-not-from-gtk-label`);
  if (layout?.textMatchesLabel !== true || layout?.layoutText !== expected.fields.text) {
    errors.push(`${mode}:layout-text-mismatch`);
  }
  if (layout?.lineCount !== 1) errors.push(`${mode}:line-count-not-1`);
  if (layout?.unknownGlyphs !== 0) errors.push(`${mode}:unknown-glyphs-nonzero`);
  if (!(layout?.totalGlyphs > 0) || !Array.isArray(layout?.runs) || layout.runs.length === 0) {
    errors.push(`${mode}:no-shaped-runs`);
  }
  if (layout?.autoDir !== expected.autoDir) errors.push(`${mode}:auto-dir-mismatch`);
  if (layout?.widgetDirection !== expected.fields.direction) errors.push(`${mode}:widget-direction-mismatch`);
  if (layout?.contextBaseDir !== expected.fields.direction) errors.push(`${mode}:context-base-dir-mismatch`);
  if (layout?.resolvedDirection !== expected.resolvedDirection) errors.push(`${mode}:resolved-direction-mismatch`);

  if (canonical(layout?.effectiveRunLanguages) !== canonical([expected.fields.language])) {
    errors.push(`${mode}:effective-language-mismatch`);
  }
  if (!layout?.contextLanguage || layout.contextLanguage === expected.fields.language) {
    errors.push(`${mode}:context-language-not-distinct-from-requested`);
  }

  const effectiveFonts = layout?.effectiveRunFonts ?? [];
  if (effectiveFonts.length === 0) {
    errors.push(`${mode}:missing-effective-fonts`);
  } else {
    for (const fontEntry of effectiveFonts) {
      if (Math.abs(Number(fontEntry.sizePx) - expected.fields.font.size) > 0.5) {
        errors.push(`${mode}:effective-font-size-mismatch`);
      }
    }
    if (mode === 'font-fallback') {
      const requestedFamily = expected.fields.font.family;
      if (effectiveFonts.some((entry) => entry.family === requestedFamily || entry.family.includes('NonexistentDuiFont'))) {
        errors.push(`${mode}:fallback-did-not-resolve-away-from-missing-font`);
      }
      if (!effectiveFonts.some((entry) => entry.family !== authored.primary.font.family)) {
        errors.push(`${mode}:fallback-did-not-change-resolved-family`);
      }
    } else {
      if (!effectiveFonts.every((entry) => entry.family === expected.fields.font.family)) {
        errors.push(`${mode}:effective-font-family-mismatch`);
      }
    }
  }

  if (expected.tokenOrder) {
    if (canonical(layout?.tokenVisualOrder) !== canonical(expected.tokenOrder)) {
      errors.push(`${mode}:token-visual-order-mismatch`);
    }
  }

  if (mode.startsWith('neutral-')) {
    if (layout?.textStrongBaseDir !== 'neutral') errors.push(`${mode}:neutral-strong-dir-mismatch`);
  } else {
    if (layout?.textStrongBaseDir !== 'ltr') errors.push(`${mode}:primary-strong-dir-mismatch`);
    const levels = layout?.runLevels ?? [];
    if (!levels.some((l) => l % 2 === 0) || !levels.some((l) => l % 2 === 1)) {
      errors.push(`${mode}:mixed-bidi-levels-missing`);
    }
  }

  const ink = analyzeFrameInk(image, authored.presentation.background, scale, threshold);
  const minInkPixels = 40 * scale * scale;
  if (ink.nonblankPixels < minInkPixels || !ink.inkBoxDevice) {
    errors.push(`${mode}:blank-or-insufficient-ink`);
  }
  const expectedInk = expectedWindowInkBox(meta, scale);
  const inkDelta = boxEdgeDelta(ink.inkBoxDevice, expectedInk);
  const edgeTolerance = 4 * scale;
  if (!inkDelta || inkDelta.maxAbsEdge > edgeTolerance) {
    errors.push(`${mode}:ink-box-out-of-bounds`);
  }

  return {
    errors,
    summary: {
      mode,
      pngSha256,
      xid: meta?.x11?.xid ?? null,
      xwdSha256: meta?.x11?.xwdSha256 ?? null,
      extractedValues: meta?.extractedValues ?? null,
      requestedFont: requested?.font?.pangoString ?? null,
      contextFont: requested?.contextFont?.pangoString ?? null,
      effectiveRunFonts: effectiveFonts.map((f) => ({
        family: f.family,
        sizePx: f.sizePx,
        describe: f.describe,
        describeAbsolute: f.describeAbsolute,
      })),
      requestedLanguage: requested?.language ?? null,
      contextLanguage: layout?.contextLanguage ?? null,
      effectiveRunLanguages: layout?.effectiveRunLanguages ?? [],
      requestedDirection: layout?.widgetDirection ?? null,
      contextBaseDir: layout?.contextBaseDir ?? null,
      textStrongBaseDir: layout?.textStrongBaseDir ?? null,
      autoDir: layout?.autoDir ?? null,
      resolvedDirection: layout?.resolvedDirection ?? null,
      runLevels: layout?.runLevels ?? [],
      totalGlyphs: layout?.totalGlyphs ?? 0,
      unknownGlyphs: layout?.unknownGlyphs ?? null,
      baselinePx: layout?.baselinePx ?? null,
      logicalExtentsPx: layout?.extentsPx?.logical ?? null,
      inkExtentsPx: layout?.extentsPx?.ink ?? null,
      pixelExtents: layout?.pixelExtents ?? null,
      layoutOffsets: layout?.layoutOffsets ?? null,
      labelBounds: meta?.labelBounds ?? null,
      labelMeasure: meta?.labelMeasure ?? null,
      tokenSpans: layout?.tokenSpans ?? [],
      tokenVisualOrder: layout?.tokenVisualOrder ?? [],
      ink,
      expectedInkDevice: expectedInk,
      inkEdgeDelta: inkDelta,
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
      const readNeutralPath = join(dir, 'read-neutral.json');
      const loweredPath = join(dir, 'lowered.json');
      if (!existsSync(readPath) || !existsSync(readNeutralPath) || !existsSync(loweredPath)) {
        errors.push('missing-lowered-artifacts');
      } else {
        const readJson = JSON.parse(readFileSync(readPath, 'utf8'));
        const readNeutralJson = JSON.parse(readFileSync(readNeutralPath, 'utf8'));
        const lowered = JSON.parse(readFileSync(loweredPath, 'utf8'));
        const recomputed = lowerCase(readJson, readNeutralJson, undefined, authored.controls);
        const matchesRecomputed = canonical(lowered) === canonical(recomputed);
        const webHasGtkLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'gtk'
            && entry.detail === GTK_TEXT_RUN_LOSS,
        ) ?? false;
        const explicitHasResidual = lowered?.directionRtlExplicitFact?.diagnostics?.some(
          (entry) => entry.code === 'platform-specific-field' && entry.field === 'pangoAutoDir',
        ) ?? false;
        planCheck = {
          matchesRecomputed,
          webHasGtkLoss,
          explicitHasResidual,
          targetSha256: sha256Text(canonical(lowered.target)),
          hashes: lowered.hashes,
        };
        if (!matchesRecomputed) errors.push('lowered-plan-replay-mismatch');
        if (!webHasGtkLoss) errors.push('missing-cross-platform-gtk-loss');
        if (!explicitHasResidual) errors.push('missing-explicit-auto-dir-residual');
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
        const targetVsTextChanged = diffFrames(frames.target.image, frames['text-changed'].image, threshold);
        const targetVsFontSize = diffFrames(frames.target.image, frames['font-size'].image, threshold);
        const targetVsFontFallback = diffFrames(frames.target.image, frames['font-fallback'].image, threshold);
        const targetVsLanguageChanged = diffFrames(frames.target.image, frames['language-changed'].image, threshold);
        const targetVsDirectionRtlAuto = diffFrames(frames.target.image, frames['direction-rtl-auto'].image, threshold);
        const targetVsDirectionRtlExplicit = diffFrames(frames.target.image, frames['direction-rtl-explicit'].image, threshold);
        const directionAutoVsExplicit = diffFrames(
          frames['direction-rtl-auto'].image,
          frames['direction-rtl-explicit'].image,
          threshold,
        );
        const neutralSourceVsTarget = diffFrames(
          frames['neutral-ltr-source'].image,
          frames['neutral-ltr-target'].image,
          threshold,
        );
        const neutralTargetVsRtl = diffFrames(
          frames['neutral-ltr-target'].image,
          frames['neutral-rtl'].image,
          threshold,
        );

        const exactSourceTargetSha256 = frames.source.hash === frames.target.hash;
        const exactTargetRepeatSha256 = frames.target.hash === frames.repeat.hash;
        const exactNeutralSourceTargetSha256 = frames['neutral-ltr-source'].hash === frames['neutral-ltr-target'].hash;

        const fontSizeGrewMetrics = (
          frames['font-size'].summary.logicalExtentsPx[2] > frames.target.summary.logicalExtentsPx[2]
          && frames['font-size'].summary.logicalExtentsPx[3] > frames.target.summary.logicalExtentsPx[3]
          && frames['font-size'].summary.baselinePx > frames.target.summary.baselinePx
          && frames['font-size'].summary.labelBounds[2] > frames.target.summary.labelBounds[2]
          && frames['font-size'].summary.labelBounds[3] > frames.target.summary.labelBounds[3]
          && frames['font-size'].summary.ink.nonblankPixels > frames.target.summary.ink.nonblankPixels
        );

        const textChangedMetrics = (
          frames['text-changed'].meta.layout.layoutText !== frames.target.meta.layout.layoutText
          && frames['text-changed'].summary.totalGlyphs !== frames.target.summary.totalGlyphs
          && frames['text-changed'].summary.logicalExtentsPx[2] !== frames.target.summary.logicalExtentsPx[2]
        );

        const fontFallbackChangedFamily = canonical(
          frames['font-fallback'].summary.effectiveRunFonts.map((f) => f.family),
        ) !== canonical(frames.target.summary.effectiveRunFonts.map((f) => f.family));

        const languagePreservedInLayout = (
          canonical(frames.target.summary.effectiveRunLanguages) === canonical([authored.primary.language])
          && canonical(frames['language-changed'].summary.effectiveRunLanguages)
            === canonical([authored.controls.languageChanged.language])
          && frames['language-changed'].summary.contextLanguage !== authored.controls.languageChanged.language
        );

        const directionAutoDivergesRequestedFromEffective = (
          frames['direction-rtl-auto'].summary.requestedDirection === 'rtl'
          && frames['direction-rtl-auto'].summary.contextBaseDir === 'rtl'
          && frames['direction-rtl-auto'].summary.autoDir === true
          && frames['direction-rtl-auto'].summary.resolvedDirection === 'ltr'
        );

        const directionExplicitFlipsOrder = (
          frames['direction-rtl-explicit'].summary.requestedDirection === 'rtl'
          && frames['direction-rtl-explicit'].summary.autoDir === false
          && frames['direction-rtl-explicit'].summary.resolvedDirection === 'rtl'
          && canonical(frames.target.summary.tokenVisualOrder) === canonical(authored.tokens.primary)
          && canonical(frames['direction-rtl-explicit'].summary.tokenVisualOrder)
            === canonical([...authored.tokens.primary].reverse())
        );

        const neutralFlipsOrderWithDefaultAutoDir = (
          frames['neutral-ltr-target'].summary.autoDir === true
          && frames['neutral-rtl'].summary.autoDir === true
          && frames['neutral-ltr-target'].summary.resolvedDirection === 'ltr'
          && frames['neutral-rtl'].summary.resolvedDirection === 'rtl'
          && canonical(frames['neutral-ltr-target'].summary.tokenVisualOrder) === canonical(authored.tokens.neutral)
          && canonical(frames['neutral-rtl'].summary.tokenVisualOrder)
            === canonical([...authored.tokens.neutral].reverse())
        );

        if (!exactSourceTargetSha256 || sourceVsTarget.overThreshold !== 0) {
          errors.push('source-target-pixel-mismatch');
        }
        if (!exactTargetRepeatSha256 || targetVsRepeat.overThreshold !== 0) {
          errors.push('target-repeat-drift');
        }
        if (!exactNeutralSourceTargetSha256 || neutralSourceVsTarget.overThreshold !== 0) {
          errors.push('neutral-source-target-pixel-mismatch');
        }
        if (!textChangedMetrics || frames.target.hash === frames['text-changed'].hash || !targetVsTextChanged.nonzero) {
          errors.push('text-changed-falsifier-failed');
        }
        if (!fontSizeGrewMetrics || frames.target.hash === frames['font-size'].hash || !targetVsFontSize.nonzero) {
          errors.push('font-size-control-failed');
        }
        if (!fontFallbackChangedFamily || frames.target.hash === frames['font-fallback'].hash || !targetVsFontFallback.nonzero) {
          errors.push('font-fallback-control-failed');
        }
        if (!languagePreservedInLayout) {
          errors.push('language-preservation-failed');
        }
        if (!directionAutoDivergesRequestedFromEffective) {
          errors.push('direction-rtl-auto-probe-failed');
        }
        if (
          !directionExplicitFlipsOrder
          || frames.target.hash === frames['direction-rtl-explicit'].hash
          || !targetVsDirectionRtlExplicit.nonzero
          || frames['direction-rtl-auto'].hash === frames['direction-rtl-explicit'].hash
          || !directionAutoVsExplicit.nonzero
        ) {
          errors.push('direction-rtl-explicit-control-failed');
        }
        if (
          !neutralFlipsOrderWithDefaultAutoDir
          || frames['neutral-ltr-target'].hash === frames['neutral-rtl'].hash
          || !neutralTargetVsRtl.nonzero
        ) {
          errors.push('neutral-rtl-control-failed');
        }

        Object.assign(comparisons, {
          exactSourceTargetSha256,
          exactTargetRepeatSha256,
          exactNeutralSourceTargetSha256,
          fontSizeGrewMetrics,
          textChangedMetrics,
          fontFallbackChangedFamily,
          languagePreservedInLayout,
          languageChangedExactPngMatch: frames.target.hash === frames['language-changed'].hash,
          directionAutoDivergesRequestedFromEffective,
          directionAutoExactTargetPngMatch: frames.target.hash === frames['direction-rtl-auto'].hash,
          directionExplicitFlipsOrder,
          neutralFlipsOrderWithDefaultAutoDir,
          sourceVsTarget,
          targetVsRepeat,
          targetVsTextChanged,
          targetVsFontSize,
          targetVsFontFallback,
          targetVsLanguageChanged,
          targetVsDirectionRtlAuto,
          targetVsDirectionRtlExplicit,
          directionAutoVsExplicit,
          neutralSourceVsTarget,
          neutralTargetVsRtl,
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
        'Authored live GtkLabel extraction of all four text.run fields (text, font, language, direction) and fresh-process registry lowering round-trip (Gtk.Label -> pango-layout) with repeat stability',
        'Direct inspection of gtk_label_get_layout / label.get_layout (zero auxiliary PangoLayout) for auto_dir, resolved direction, per-run bidi levels, resolved Pango fonts, effective per-run languages, glyph counts/advances, layout extents/baseline, and per-character visual positions',
        'Differentiation of context CSS font vs requested PangoAttrFontDesc vs effective per-run resolved PangoFont (including multi-run fallback on missing font + DejaVu Sans Mono)',
        'End-to-end language preservation from PangoAttrLanguage into shaped PangoItem.analysis.language (en-us -> fr, both distinct from C.UTF-8 context language) without assuming language change must alter pixels',
        'Single-field typography controls: text change, font size increase (18px -> 28px), font family fallback, and bidi direction across three regimes (mixed-bidi default auto_dir=true where requested rtl stays effective ltr; mixed-bidi explicit auto_dir=false reversing visual order and pixels; neutral-only default auto_dir=true reversing natively)',
        'Full-frame GSK Cairo PNG ink/extents agreement and mapped X11 root drawable XWD parity at 390x844 and 1440x920, scales 1 and 2 on GTK 4.24.1',
      ],
      untestedOrGaps: [
        'Pango markup (use-markup=true), mnemonics (use-underline=true), and OpenType/CSS font-feature-settings lists (referenced in GTK registry loss string)',
        'Multi-line text wrapping, ellipsization, justification, letter-spacing, line-height/line-spacing, and constrained viewports narrower than the label natural width',
        'Complex script shaping beyond Latin + Hebrew + digits/punctuation under fonts-dejavu-core (Arabic contextual joining/ligatures in GtkLabel, Indic/Devanagari, Thai, CJK vertical layout, variation selectors, and color emoji)',
        'Language-sensitive OpenType locl glyph substitutions in scripts/fonts that actually change pixels (this probe verifies Pango language propagation without assuming a pixel diff)',
        'Field-shape difference: GTK records font as {family, size, unit, weight, style} from PangoFontDescription, whereas prior web/iOS/Android/macOS fixtures used {size,lineHeight}, {family,size,weight}, {family,sizeSp}, and {name,size}',
        'Cross-platform rendering in Web/iOS/Android/macOS (only registry lowering to web shape-text and loss diagnostics are verified here)',
        'Subpixel antialiasing, hinting/LCD filter variations, non-integer DPI scaling, and physical display scanout (0 physical display samples acquired)',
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
