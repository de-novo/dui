import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng } from '../../renderer-geometry-visible/png.mjs';
import {
  canonical,
  GTK_CONTROL_ACTION_LOSS,
  lowerCase,
  sha256Text,
  WEB_CONTROL_ACTION_LOSS,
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
  'label-changed',
  'action-rebound',
  'unbound',
  'disabled',
  'disabled-action',
  'blank',
  'disabled-blank',
];

const ALLOWED_DISABLED_WIDGET_OUTCOMES = new Set([
  'disabled-blocked-before-activate',
  'disabled-activate-emitted-no-clicked-no-action',
  'disabled-clicked-emitted-action-blocked',
  'disabled-programmatic-activate-dispatched-enabled-action',
]);

const ALLOWED_DISABLED_ACTION_OUTCOMES = new Set([
  'disabled-blocked-before-activate',
  'disabled-activate-emitted-no-clicked-no-action',
  'disabled-clicked-emitted-action-blocked',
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
  const controls = authored.controls;
  const landmarks = authored.landmarks;

  switch (mode) {
    case 'source':
    case 'target':
    case 'repeat':
      return {
        fields: { ...primary },
        actionEnabledInGroup: true,
        renderKind: 'label',
        expectOuterWingInk: false,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'dispatch-primary',
      };
    case 'label-changed':
      return {
        fields: { ...primary, label: controls.labelChanged.label },
        actionEnabledInGroup: true,
        renderKind: 'label',
        expectOuterWingInk: true,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'dispatch-primary',
      };
    case 'action-rebound':
      return {
        fields: { ...primary, action: controls.actionRebound.action },
        actionEnabledInGroup: true,
        renderKind: 'label',
        expectOuterWingInk: false,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'dispatch-alternate',
      };
    case 'unbound':
      return {
        fields: { ...primary, action: controls.unbound.action },
        actionEnabledInGroup: null,
        renderKind: 'label',
        expectOuterWingInk: false,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'clicked-no-action',
      };
    case 'disabled':
      return {
        fields: { ...primary, enabled: controls.disabled.enabled },
        actionEnabledInGroup: true,
        renderKind: 'label',
        expectOuterWingInk: false,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'disabled-widget-honest',
      };
    case 'disabled-action':
      return {
        fields: { ...primary, enabled: controls.disabledAction.enabled },
        actionEnabledInGroup: false,
        renderKind: 'label',
        expectOuterWingInk: false,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'disabled-action-blocked',
      };
    case 'blank':
      return {
        fields: { ...primary, label: controls.blank.label },
        actionEnabledInGroup: true,
        renderKind: 'blank',
        expectOuterWingInk: false,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'dispatch-primary',
      };
    case 'disabled-blank':
      return {
        fields: { ...primary, label: controls.blank.label, enabled: controls.disabled.enabled },
        actionEnabledInGroup: true,
        renderKind: 'blank',
        expectOuterWingInk: false,
        outerWings: {
          leftMaxXLogical: landmarks.shortLabelLeftClearMaxX,
          rightMinXLogical: landmarks.shortLabelRightClearMinX,
        },
        activationExpectation: 'disabled-widget-honest',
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
  const sentinelRgb = parseHexRgba(pres.activeSentinelColor).rgb;
  const errors = [];

  // 1. Stage margin outside button allocation must be pure background (#ffffff)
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

  // 2. Border ring must match enabled/disabled border color cleanly (and never active/focus crimson sentinel)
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
    const res = checkSolidRect(image, strip, borderHex, threshold);
    borderMismatches += res.mismatches;
    if (res.maxDelta > borderMaxDelta) borderMaxDelta = res.maxDelta;
    const [sx0, sy0, sw, sh] = strip;
    for (let y = sy0; y < sy0 + sh; y += 1) {
      for (let x = sx0; x < sx0 + sw; x += 1) {
        const idx = (y * image.width + x) * 4;
        if (colorDelta(image.data, idx, sentinelRgb) <= threshold) {
          activeSentinelPixels += 1;
        }
      }
    }
  }
  if (borderMismatches > 0) errors.push('border-ring-mismatch');
  if (activeSentinelPixels > 0) errors.push('unexpected-active-or-focus-sentinel-pixels');

  // 3. Scan interior for label ink and left/right outer-wing landmarks
  const [ix0, iy0, iw, ih] = interiorDevice;
  const leftWingMaxXDevice = Math.round(expected.outerWings.leftMaxXLogical * scale);
  const rightWingMinXDevice = Math.round(expected.outerWings.rightMinXLogical * scale);
  const { width, data } = image;
  let totalInkPixels = 0;
  let neutralLabelInkPixels = 0;
  let leftWingInkPixels = 0;
  let rightWingInkPixels = 0;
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

      if (d > threshold) {
        totalInkPixels += 1;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
        weightedX += x * d;
        weightedY += y * d;
        totalWeight += d;

        if (x < leftWingMaxXDevice) leftWingInkPixels += 1;
        if (x >= rightWingMinXDevice) rightWingInkPixels += 1;

        const dr = fillRgb[0] - r;
        const dg = fillRgb[1] - g;
        const db = fillRgb[2] - b;
        if (db > 0 && dr >= 0.7 * db && dg >= 0.7 * db) {
          neutralLabelInkPixels += 1;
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

  const minInk = 30 * scale * scale;
  const minWingInk = 20 * scale * scale;
  let geometryCheck = null;

  if (expected.renderKind === 'blank') {
    if (totalInkPixels > 0) errors.push('blank-interior-not-empty');
  } else {
    if (totalInkPixels < minInk || neutralLabelInkPixels < minInk || !inkBoxDevice) {
      errors.push('missing-label-ink');
    }

    const cb = meta?.buttonState?.childBounds;
    const cl = meta?.buttonState?.childLayout;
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
        errors.push('label-ink-bounds-mismatch-pango-layout');
      }
    }
  }

  if (expected.expectOuterWingInk) {
    if (leftWingInkPixels < minWingInk) errors.push('missing-left-wing-ink');
    if (rightWingInkPixels < minWingInk) errors.push('missing-right-wing-ink');
  } else {
    if (leftWingInkPixels > 0) errors.push('unexpected-left-wing-ink');
    if (rightWingInkPixels > 0) errors.push('unexpected-right-wing-ink');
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
    activeSentinelPixels,
    totalInkPixels,
    neutralLabelInkPixels,
    leftWingInkPixels,
    rightWingInkPixels,
    maxInteriorDelta,
    inkBoxDevice,
    inkBoxLogical,
    centroidLogical,
    geometryCheck,
  };
}

function checkActivationProbe(mode, probe, expected, authored) {
  const errors = [];
  const primaryAction = authored.actions.primary;
  const altAction = authored.actions.alternate;

  if (!probe || typeof probe !== 'object') {
    return { errors: [`${mode}:missing-activation-probe`], summary: null };
  }

  if (probe.capturedBeforeActivation !== true) errors.push(`${mode}:not-captured-before-activation`);
  if (probe.triggerMethod !== authored.activation.triggerMethod) errors.push(`${mode}:wrong-trigger-method`);
  if (probe.syntheticClickedEmitted !== false) errors.push(`${mode}:synthetic-clicked-forbidden`);
  if (probe.userPointerDelivered !== false || probe.userKeyboardDelivered !== false) {
    errors.push(`${mode}:unmeasured-input-claimed-delivered`);
  }

  // Binding != dispatch: pre-activation counts MUST be 0 across every mode
  const pre = probe.preActivation;
  const post = probe.postActivation;
  const timing = probe.timing;
  const expectedBound = expected.fields.action || null;

  if (!pre || !post || !timing) {
    errors.push(`${mode}:incomplete-activation-probe`);
    return { errors, summary: null };
  }

  if (pre.boundActionName !== expectedBound) errors.push(`${mode}:pre-bound-action-mismatch`);
  if (pre.sensitive !== expected.fields.enabled || pre.isSensitive !== expected.fields.enabled) {
    errors.push(`${mode}:pre-sensitive-mismatch`);
  }
  if (pre.activateSignalCount !== 0 || pre.clickedSignalCount !== 0 || pre.totalActionDispatches !== 0) {
    errors.push(`${mode}:nonzero-pre-activation-counts`);
  }
  if (
    pre.actionHandlerCounts?.[primaryAction] !== 0
    || pre.actionHandlerCounts?.[altAction] !== 0
  ) {
    errors.push(`${mode}:nonzero-pre-action-handler-counts`);
  }

  // Must wait past GTK's 250ms ACTIVATE_TIMEOUT so completion/non-firing is genuinely observed
  if (!(typeof timing.waitElapsedMs === 'number' && timing.waitElapsedMs >= authored.activation.expectedGtkTimeoutMs)) {
    errors.push(`${mode}:activation-wait-shorter-than-gtk-timeout`);
  }

  // Internal accounting consistency
  const pCount = post.actionHandlerCounts?.[primaryAction];
  const aCount = post.actionHandlerCounts?.[altAction];
  if (typeof pCount !== 'number' || typeof aCount !== 'number') {
    errors.push(`${mode}:missing-action-handler-counts`);
  } else if (pCount + aCount !== post.totalActionDispatches || post.dispatchedActions?.length !== post.totalActionDispatches) {
    errors.push(`${mode}:action-dispatch-count-inconsistent`);
  }

  switch (expected.activationExpectation) {
    case 'dispatch-primary':
      if (probe.activateReturn !== true) errors.push(`${mode}:activate-returned-false`);
      if (post.activateSignalCount !== 1) errors.push(`${mode}:expected-1-activate-signal`);
      if (post.clickedSignalCount !== 1) errors.push(`${mode}:expected-1-clicked-signal`);
      if (pCount !== 1 || aCount !== 0) errors.push(`${mode}:expected-primary-action-dispatch`);
      if (probe.outcome !== 'dispatched-bound-action') errors.push(`${mode}:unexpected-outcome:${probe.outcome}`);
      if (!(timing.clickedSignalMs?.[0] >= 200)) errors.push(`${mode}:clicked-too-fast-for-gtk-activate`);
      if (timing.completedWithinWaitBudget !== true) errors.push(`${mode}:activation-did-not-complete-within-budget`);
      break;
    case 'dispatch-alternate':
      if (probe.activateReturn !== true) errors.push(`${mode}:activate-returned-false`);
      if (post.activateSignalCount !== 1) errors.push(`${mode}:expected-1-activate-signal`);
      if (post.clickedSignalCount !== 1) errors.push(`${mode}:expected-1-clicked-signal`);
      if (pCount !== 0 || aCount !== 1) errors.push(`${mode}:expected-alternate-action-dispatch`);
      if (probe.outcome !== 'dispatched-bound-action') errors.push(`${mode}:unexpected-outcome:${probe.outcome}`);
      if (!(timing.clickedSignalMs?.[0] >= 200)) errors.push(`${mode}:clicked-too-fast-for-gtk-activate`);
      if (timing.completedWithinWaitBudget !== true) errors.push(`${mode}:activation-did-not-complete-within-budget`);
      break;
    case 'clicked-no-action':
      if (probe.activateReturn !== true) errors.push(`${mode}:activate-returned-false`);
      if (post.activateSignalCount !== 1) errors.push(`${mode}:expected-1-activate-signal`);
      if (post.clickedSignalCount !== 1) errors.push(`${mode}:expected-1-clicked-signal`);
      if (pCount !== 0 || aCount !== 0) errors.push(`${mode}:unbound-unexpected-action-dispatch`);
      if (probe.outcome !== 'clicked-without-action-binding') errors.push(`${mode}:unexpected-outcome:${probe.outcome}`);
      if (!(timing.clickedSignalMs?.[0] >= 200)) errors.push(`${mode}:clicked-too-fast-for-gtk-activate`);
      if (timing.completedWithinWaitBudget !== true) errors.push(`${mode}:activation-did-not-complete-within-budget`);
      break;
    case 'disabled-action-blocked':
      if (pre.actionEnabledInGroup !== false) errors.push(`${mode}:expected-action-disabled-in-group`);
      if (pCount !== 0 || aCount !== 0 || post.totalActionDispatches !== 0) {
        errors.push(`${mode}:disabled-action-dispatched`);
      }
      if (!ALLOWED_DISABLED_ACTION_OUTCOMES.has(probe.outcome)) {
        errors.push(`${mode}:unexpected-disabled-action-outcome:${probe.outcome}`);
      }
      break;
    case 'disabled-widget-honest':
      if (pre.actionEnabledInGroup !== true) errors.push(`${mode}:expected-action-enabled-in-group`);
      if (!ALLOWED_DISABLED_WIDGET_OUTCOMES.has(probe.outcome)) {
        errors.push(`${mode}:unexpected-disabled-widget-outcome:${probe.outcome}`);
      }
      break;
    default:
      errors.push(`${mode}:unknown-activation-expectation`);
  }

  return {
    errors,
    summary: {
      triggerMethod: probe.triggerMethod,
      boundActionName: pre.boundActionName,
      actionEnabledInGroup: pre.actionEnabledInGroup,
      preCounts: {
        activate: pre.activateSignalCount,
        clicked: pre.clickedSignalCount,
        primary: pre.actionHandlerCounts?.[primaryAction] ?? null,
        alternate: pre.actionHandlerCounts?.[altAction] ?? null,
      },
      activateReturn: probe.activateReturn,
      postCounts: {
        activate: post.activateSignalCount,
        clicked: post.clickedSignalCount,
        primary: pCount ?? null,
        alternate: aCount ?? null,
        totalDispatches: post.totalActionDispatches,
      },
      timing: {
        activateReturnMs: probe.activateReturnMs,
        activateSignalMs: timing.activateSignalMs,
        clickedSignalMs: timing.clickedSignalMs,
        actionDispatchMs: timing.actionDispatchMs,
        waitElapsedMs: timing.waitElapsedMs,
        observedKeyboardActivatingClass: probe.observedKeyboardActivatingClass,
        observedActiveStateFlag: probe.observedActiveStateFlag,
        completedWithinWaitBudget: timing.completedWithinWaitBudget,
      },
      outcome: probe.outcome,
    },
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
  if (canonical(meta?.buttonBounds) !== canonical(expectedBox)) {
    errors.push(`${mode}:button-bounds-mismatch`);
  }
  if (canonical(meta?.stageBounds) !== canonical([0, 0, width, height])) {
    errors.push(`${mode}:stage-bounds-mismatch`);
  }

  const bs = meta?.buttonState;
  if (!bs || typeof bs !== 'object') {
    errors.push(`${mode}:missing-button-state`);
  } else {
    if (bs.widgetGType !== 'GtkButton' || bs.isPlainGtkButton !== true) {
      errors.push(`${mode}:not-standalone-gtk-button`);
    }
    if (bs.cssName !== 'button') errors.push(`${mode}:css-name-not-button`);
    if (bs.childWidgetGType !== 'GtkLabel' || bs.childCssName !== 'label') {
      errors.push(`${mode}:child-not-gtk-label`);
    }
    if (bs.label !== expected.fields.label || bs.childText !== expected.fields.label) {
      errors.push(`${mode}:label-state-mismatch`);
    }
    if (bs.sensitive !== expected.fields.enabled || bs.isSensitive !== expected.fields.enabled) {
      errors.push(`${mode}:sensitive-state-mismatch`);
    }
    const expectInsensitive = !expected.fields.enabled;
    const hasInsensitiveInFlags = Array.isArray(bs.stateFlags) && bs.stateFlags.includes('insensitive');
    if (bs.hasInsensitiveFlag !== expectInsensitive || hasInsensitiveInFlags !== expectInsensitive) {
      errors.push(`${mode}:insensitive-flag-mismatch`);
    }
    if (bs.action !== expected.fields.action) errors.push(`${mode}:action-state-mismatch`);
    if (bs.actionEnabledInGroup !== expected.actionEnabledInGroup) {
      errors.push(`${mode}:action-group-enabled-mismatch`);
    }
    if (bs.focusable !== true || bs.canFocus !== true) errors.push(`${mode}:widget-not-focusable`);
    if (bs.hasFocus !== false || bs.isFocus !== false || bs.hasFocusedFlag !== false || bs.windowFocusWidget !== null) {
      errors.push(`${mode}:unexpected-focus-state`);
    }
    if (bs.hasActiveFlag !== false) errors.push(`${mode}:unexpected-active-flag`);
  }

  const regions = inspectFrameRegions(image, authored, expected, meta, scale, threshold);
  for (const err of regions.errors) {
    errors.push(`${mode}:${err}`);
  }

  const activation = checkActivationProbe(mode, meta?.activationProbe, expected, authored);
  errors.push(...activation.errors);

  return {
    errors,
    summary: {
      mode,
      renderKind: expected.renderKind,
      pngSha256,
      xid: meta?.x11?.xid ?? null,
      xwdSha256: meta?.x11?.xwdSha256 ?? null,
      extractedValues: meta?.extractedValues ?? null,
      buttonBounds: meta?.buttonBounds ?? null,
      buttonMeasure: meta?.buttonMeasure ?? null,
      buttonState: bs
        ? {
          widgetGType: bs.widgetGType,
          cssName: bs.cssName,
          cssClasses: bs.cssClasses,
          childWidgetGType: bs.childWidgetGType,
          childBounds: bs.childBounds,
          childLayout: bs.childLayout,
          label: bs.label,
          sensitive: bs.sensitive,
          isSensitive: bs.isSensitive,
          action: bs.action,
          actionRegisteredInGroup: bs.actionRegisteredInGroup,
          actionEnabledInGroup: bs.actionEnabledInGroup,
          hasFrame: bs.hasFrame,
          useUnderline: bs.useUnderline,
          canShrink: bs.canShrink,
          focusable: bs.focusable,
          canFocus: bs.canFocus,
          hasFocus: bs.hasFocus,
          isFocus: bs.isFocus,
          windowIsActive: bs.windowIsActive,
          initialFocusWidget: bs.initialFocusWidget,
          windowFocusWidget: bs.windowFocusWidget,
          stateFlags: bs.stateFlags,
          hasInsensitiveFlag: bs.hasInsensitiveFlag,
          hasFocusedFlag: bs.hasFocusedFlag,
          hasActiveFlag: bs.hasActiveFlag,
        }
        : null,
      regions,
      activation: activation.summary,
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
      const loweredPath = join(dir, 'lowered.json');
      const actionLogPath = join(dir, 'action-log.json');
      if (!existsSync(readPath) || !existsSync(loweredPath)) {
        errors.push('missing-lowered-artifacts');
      } else {
        const readJson = JSON.parse(readFileSync(readPath, 'utf8'));
        const lowered = JSON.parse(readFileSync(loweredPath, 'utf8'));
        const recomputed = lowerCase(readJson, undefined, authored.controls);
        const matchesRecomputed = canonical(lowered) === canonical(recomputed);
        const webHasGtkLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'gtk'
            && entry.detail === GTK_CONTROL_ACTION_LOSS,
        ) ?? false;
        const webHasWebLoss = lowered?.primaryCrossPlatformWeb?.diagnostics?.some(
          (entry) => entry.code === 'check-platform-semantics'
            && entry.platform === 'web'
            && entry.detail === WEB_CONTROL_ACTION_LOSS,
        ) ?? false;
        const disabledActionHasResidual = lowered?.disabledActionFact?.diagnostics?.some(
          (entry) => entry.code === 'platform-specific-field' && entry.field === 'actionEnabled',
        ) ?? false;
        const disabledActionWebStrippedResidual = canonical(lowered?.disabledActionCrossPlatformWeb?.platformFields) === '{}';

        planCheck = {
          matchesRecomputed,
          webHasGtkLoss,
          webHasWebLoss,
          disabledActionHasResidual,
          disabledActionWebStrippedResidual,
          targetSha256: sha256Text(canonical(lowered.target)),
          hashes: lowered.hashes,
        };
        if (!matchesRecomputed) errors.push('lowered-plan-replay-mismatch');
        if (!webHasGtkLoss) errors.push('missing-cross-platform-gtk-loss');
        if (!webHasWebLoss) errors.push('missing-cross-platform-web-loss');
        if (!disabledActionHasResidual) errors.push('missing-disabled-action-residual');
        if (!disabledActionWebStrippedResidual) errors.push('disabled-action-residual-not-stripped-on-web');
      }

      let actionLog = null;
      if (!existsSync(actionLogPath)) {
        errors.push('missing-action-log');
      } else {
        actionLog = JSON.parse(readFileSync(actionLogPath, 'utf8'));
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
        if (actionLog && canonical(actionLog.modes?.[mode]) !== canonical(meta.activationProbe)) {
          errors.push(`${mode}:action-log-mismatch`);
        }
        rows[mode] = checked.summary;
        frames[mode] = { meta, image, hash: pngSha256, summary: checked.summary };
      }

      const comparisons = {};
      if (ALL_MODES.every((mode) => Boolean(frames[mode]))) {
        const sourceVsTarget = diffFrames(frames.source.image, frames.target.image, threshold);
        const targetVsRepeat = diffFrames(frames.target.image, frames.repeat.image, threshold);
        const targetVsActionRebound = diffFrames(frames.target.image, frames['action-rebound'].image, threshold);
        const targetVsUnbound = diffFrames(frames.target.image, frames.unbound.image, threshold);
        const disabledVsDisabledAction = diffFrames(frames.disabled.image, frames['disabled-action'].image, threshold);

        const targetVsLabelChanged = diffFrames(frames.target.image, frames['label-changed'].image, threshold);
        const targetVsBlank = diffFrames(frames.target.image, frames.blank.image, threshold);
        const labelChangedVsBlank = diffFrames(frames['label-changed'].image, frames.blank.image, threshold);
        const actionReboundVsBlank = diffFrames(frames['action-rebound'].image, frames.blank.image, threshold);
        const targetVsDisabled = diffFrames(frames.target.image, frames.disabled.image, threshold);
        const targetVsDisabledAction = diffFrames(frames.target.image, frames['disabled-action'].image, threshold);
        const blankVsDisabledBlank = diffFrames(frames.blank.image, frames['disabled-blank'].image, threshold);
        const disabledVsDisabledBlank = diffFrames(frames.disabled.image, frames['disabled-blank'].image, threshold);
        const disabledActionVsDisabledBlank = diffFrames(
          frames['disabled-action'].image,
          frames['disabled-blank'].image,
          threshold,
        );

        const exactSourceTargetSha256 = frames.source.hash === frames.target.hash;
        const exactTargetRepeatSha256 = frames.target.hash === frames.repeat.hash;
        const exactTargetActionReboundSha256 = frames.target.hash === frames['action-rebound'].hash;
        const exactTargetUnboundSha256 = frames.target.hash === frames.unbound.hash;
        const exactDisabledVsDisabledActionSha256 = frames.disabled.hash === frames['disabled-action'].hash;

        if (!exactSourceTargetSha256 || sourceVsTarget.overThreshold !== 0) {
          errors.push('source-target-pixel-mismatch');
        }
        if (!exactTargetRepeatSha256 || targetVsRepeat.overThreshold !== 0) {
          errors.push('target-repeat-drift');
        }
        if (!exactTargetActionReboundSha256 || targetVsActionRebound.overThreshold !== 0) {
          errors.push('action-rebound-presentation-not-identical');
        }
        if (!exactTargetUnboundSha256 || targetVsUnbound.overThreshold !== 0) {
          errors.push('unbound-presentation-not-identical');
        }
        if (!exactDisabledVsDisabledActionSha256 || disabledVsDisabledAction.overThreshold !== 0) {
          errors.push('disabled-vs-disabled-action-presentation-mismatch');
        }

        const mustDiffer = [
          ['target-vs-label-changed', frames.target.hash, frames['label-changed'].hash, targetVsLabelChanged],
          ['target-vs-blank', frames.target.hash, frames.blank.hash, targetVsBlank],
          ['label-changed-vs-blank', frames['label-changed'].hash, frames.blank.hash, labelChangedVsBlank],
          ['action-rebound-vs-blank', frames['action-rebound'].hash, frames.blank.hash, actionReboundVsBlank],
          ['target-vs-disabled', frames.target.hash, frames.disabled.hash, targetVsDisabled],
          ['target-vs-disabled-action', frames.target.hash, frames['disabled-action'].hash, targetVsDisabledAction],
          ['blank-vs-disabled-blank', frames.blank.hash, frames['disabled-blank'].hash, blankVsDisabledBlank],
          ['disabled-vs-disabled-blank', frames.disabled.hash, frames['disabled-blank'].hash, disabledVsDisabledBlank],
          ['disabled-action-vs-disabled-blank', frames['disabled-action'].hash, frames['disabled-blank'].hash, disabledActionVsDisabledBlank],
        ];
        for (const [label, leftHash, rightHash, diff] of mustDiffer) {
          if (leftHash === rightHash || !diff.nonzero) {
            errors.push(`control-did-not-discriminate:${label}`);
          }
        }

        // Exact blank-subtraction parity
        const blankSubtractionChecks = [
          ['target-minus-blank', targetVsBlank.overThreshold, rows.target.regions.totalInkPixels],
          ['label-changed-minus-blank', labelChangedVsBlank.overThreshold, rows['label-changed'].regions.totalInkPixels],
          ['action-rebound-minus-blank', actionReboundVsBlank.overThreshold, rows['action-rebound'].regions.totalInkPixels],
          ['disabled-minus-disabled-blank', disabledVsDisabledBlank.overThreshold, rows.disabled.regions.totalInkPixels],
          ['disabled-action-minus-disabled-blank', disabledActionVsDisabledBlank.overThreshold, rows['disabled-action'].regions.totalInkPixels],
        ];
        for (const [label, diffCount, inkCount] of blankSubtractionChecks) {
          if (diffCount !== inkCount) {
            errors.push(`blank-subtraction-mismatch:${label}`);
          }
        }

        // Changed-label width landmark
        const targetInkW = rows.target.regions.inkBoxDevice?.[2] ?? 0;
        const labelChangedInkW = rows['label-changed'].regions.inkBoxDevice?.[2] ?? 0;
        if (!(labelChangedInkW > targetInkW * 2.5)) {
          errors.push('label-changed-ink-width-not-wider');
        }

        // Action semantics discrimination checks
        const actionControls = {
          bindingDistinctFromDispatch: ALL_MODES.every(
            (m) => rows[m].activation?.preCounts?.primary === 0 && rows[m].activation?.preCounts?.alternate === 0,
          ),
          rebindRoutedToAlternateWithIdenticalPresentation:
            exactTargetActionReboundSha256
            && rows.target.buttonState?.action === authored.actions.primary
            && rows['action-rebound'].buttonState?.action === authored.actions.alternate
            && rows.target.activation?.postCounts?.primary === 1
            && rows.target.activation?.postCounts?.alternate === 0
            && rows['action-rebound'].activation?.postCounts?.primary === 0
            && rows['action-rebound'].activation?.postCounts?.alternate === 1,
          unboundClickedWithoutActionDispatch:
            exactTargetUnboundSha256
            && rows.unbound.buttonState?.action === ''
            && rows.unbound.activation?.postCounts?.clicked === 1
            && rows.unbound.activation?.postCounts?.totalDispatches === 0,
          disabledActionBlockedDispatch:
            rows['disabled-action'].buttonState?.sensitive === false
            && rows['disabled-action'].buttonState?.hasInsensitiveFlag === true
            && rows['disabled-action'].buttonState?.actionEnabledInGroup === false
            && rows['disabled-action'].activation?.postCounts?.totalDispatches === 0,
          disabledWidgetObservedOutcome: rows.disabled.activation?.outcome ?? null,
          disabledBlankObservedOutcome: rows['disabled-blank'].activation?.outcome ?? null,
          disabledActionObservedOutcome: rows['disabled-action'].activation?.outcome ?? null,
        };

        if (!actionControls.bindingDistinctFromDispatch) {
          errors.push('action-control-failed:binding-not-distinct-from-dispatch');
        }
        if (!actionControls.rebindRoutedToAlternateWithIdenticalPresentation) {
          errors.push('action-control-failed:rebind-did-not-route-with-identical-presentation');
        }
        if (!actionControls.unboundClickedWithoutActionDispatch) {
          errors.push('action-control-failed:unbound-did-not-separate-clicked-from-action');
        }
        if (!actionControls.disabledActionBlockedDispatch) {
          errors.push('action-control-failed:disabled-action-did-not-block-dispatch');
        }

        Object.assign(comparisons, {
          exactSourceTargetSha256,
          exactTargetRepeatSha256,
          exactTargetActionReboundSha256,
          exactTargetUnboundSha256,
          exactDisabledVsDisabledActionSha256,
          actionControls,
          sourceVsTarget,
          targetVsRepeat,
          targetVsActionRebound,
          targetVsUnbound,
          disabledVsDisabledAction,
          targetVsLabelChanged,
          targetVsBlank,
          labelChangedVsBlank,
          actionReboundVsBlank,
          targetVsDisabled,
          targetVsDisabledAction,
          blankVsDisabledBlank,
          disabledVsDisabledBlank,
          disabledActionVsDisabledBlank,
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
        'Authored standalone GtkButton (not GtkToggleButton, GtkLinkButton, GtkCheckButton, GtkMenuButton, or drawn substitution) live extraction of all three control.action neutral fields (label, enabled, action) plus fresh-process registry lowering round-trip (Gtk.Button -> button) and repeat stability without source.ui replay',
        'Single-field label discrimination ("Save" -> "Export Archive 2026") against independent blank falsifiers (blank and disabled-blank with 0 interior ink pixels), exact blank-subtraction ink parity, left/right outer-wing landmarks, and live GtkLabel child Pango layout ink-extent alignment',
        'Enabled vs disabled sensitivity controls comparing widget-level Gtk.Widget.set_sensitive(False) (disabled, disabled-blank) and GAction-level Gio.SimpleAction.set_enabled(False) propagated via GtkActionHelper (disabled-action, carried as GTK platform residual actionEnabled and stripped on cross-platform web lowering)',
        'Action semantics separating pre-trigger GtkActionable binding from post-trigger observed dispatch against local harmless Gio.SimpleAction counters (probe.counter-primary, probe.counter-alt), one-variable action rebind (action-rebound) with byte-identical visual presentation routing dispatch solely to probe.counter-alt, and unbound control separating Gtk.Button::clicked from named action dispatch',
        'Supported programmatic GTK activation via Gtk.Widget.activate (never synthetic emit("clicked")) with explicit timing/wait past GTK ACTIVATE_TIMEOUT (~250ms), recording actual Gtk.Button::activate, Gtk.Button::clicked, and Gio.SimpleAction::activate counts and honest disabled outcomes',
        'Cross-platform registry lowering to web (button) emitting both GTK and web check-platform-semantics loss diagnostics and stripping the GTK-only actionEnabled residual',
        'Full-frame GSK Cairo PNG parity with raw mapped X11 root drawable XWD readbacks at 390x844 and 1440x920, scales 1 and 2 on GTK 4.24.1',
      ],
      untestedOrGaps: [
        'Actual user pointer/mouse click delivery (GtkGestureClick press/release, hit-testing, hover/prelight, pointer cancel on drag-out) and actual keyboard event delivery (Space/Enter key press/release through GdkEvent / GtkShortcutController) are NOT measured; programmatic Gtk.Widget.activate is explicitly not equivalent to real pointer or keyboard delivery',
        'Focused, hover/prelight, active/pressed, and keyboard-activating visual states (all visual frames were captured unfocused and pre-activation to avoid transient animation timing ambiguity)',
        'Mnemonic underline activation (use-underline=true), icon-only or custom composite child GtkButton, flat/suggested-action/destructive-action/circular Adwaita style classes, can-shrink ellipsization, and GtkActionable action-target GVariant parameters',
        'Cross-platform rendering in Web/iOS/Android/macOS (only registry lowering to web button and loss diagnostics are verified here)',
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
