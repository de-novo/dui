import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { encodePng } from '../../renderer-geometry-visible/png.mjs';
import { lowerCase } from './lower.mjs';
import {
  ALL_MODES,
  modeExpectedSpec,
  parseHexRgba,
  scoreEvidence,
} from './score.mjs';
import { verifyControlActionDisplay } from './verify-display.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function encodeSyntheticXwd(width, height, rgba) {
  const headerSize = 104;
  const stride = width * 4;
  const out = Buffer.alloc(headerSize + height * stride);
  const header = [
    headerSize, 7, 2, 24, width, height, 0, 0,
    32, 0, 32, 32, stride, 4, 0xff0000, 0xff00,
    0xff, 8, 0, 0, width, height, 0, 0, 0,
  ];
  for (let i = 0; i < 25; i += 1) out.writeUInt32BE(header[i], i * 4);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const a = headerSize + y * stride + x * 4;
      const b = (y * width + x) * 4;
      out[a] = rgba[b + 2];
      out[a + 1] = rgba[b + 1];
      out[a + 2] = rgba[b];
      out[a + 3] = 0;
    }
  }
  return out;
}

function fillRect(rgba, frameW, rect, rgb, alpha = 1) {
  const [x0, y0, w, h] = rect;
  for (let y = y0; y < y0 + h; y += 1) {
    for (let x = x0; x < x0 + w; x += 1) {
      const idx = (y * frameW + x) * 4;
      if (alpha >= 1) {
        rgba[idx] = rgb[0];
        rgba[idx + 1] = rgb[1];
        rgba[idx + 2] = rgb[2];
        rgba[idx + 3] = 255;
      } else {
        rgba[idx] = Math.round(rgba[idx] * (1 - alpha) + rgb[0] * alpha);
        rgba[idx + 1] = Math.round(rgba[idx + 1] * (1 - alpha) + rgb[1] * alpha);
        rgba[idx + 2] = Math.round(rgba[idx + 2] * (1 - alpha) + rgb[2] * alpha);
        rgba[idx + 3] = 255;
      }
    }
  }
}

function syntheticLabelMetrics(label) {
  const pres = authored.presentation;
  const w = label.length * 8;
  const h = 12;
  const cx = pres.stagePadding + pres.box.width / 2;
  const cy = pres.stagePadding + pres.box.height / 2;
  const x0 = Math.round(cx - w / 2);
  const y0 = Math.round(cy - h / 2);
  return { x0, y0, w, h };
}

function renderSyntheticButtonFrame(width, height, scale, expected, override = {}) {
  const pres = authored.presentation;
  const w = width * scale;
  const h = height * scale;
  const rgba = Buffer.alloc(w * h * 4);
  const bg = parseHexRgba(pres.background).rgb;
  fillRect(rgba, w, [0, 0, w, h], bg);

  const enabled = override.renderEnabled ?? expected.fields.enabled;
  const fillRgb = parseHexRgba(enabled ? pres.enabledFill : pres.disabledFill).rgb;
  const borderRgb = parseHexRgba(
    override.injectActiveSentinel ? pres.activeSentinelColor : (enabled ? pres.enabledBorder : pres.disabledBorder),
  ).rgb;
  const pad = pres.stagePadding;
  const bw = pres.borderWidth;
  const boxX = pad * scale;
  const boxY = pad * scale;
  const boxW = pres.box.width * scale;
  const boxH = pres.box.height * scale;
  const bwDev = bw * scale;

  fillRect(rgba, w, [boxX, boxY, boxW, boxH], borderRgb);
  fillRect(rgba, w, [boxX + bwDev, boxY + bwDev, boxW - 2 * bwDev, boxH - 2 * bwDev], fillRgb);

  const renderKind = override.renderKind ?? expected.renderKind;
  const labelText = override.renderLabel ?? expected.fields.label;
  if (renderKind !== 'blank' && labelText.length > 0) {
    const inkRgb = parseHexRgba(enabled ? pres.enabledTextColor : pres.disabledTextColor).rgb;
    const { x0, y0 } = syntheticLabelMetrics(labelText);
    for (let i = 0; i < labelText.length; i += 1) {
      if (labelText.charCodeAt(i) === 32) continue;
      const gx = (x0 + i * 8) * scale;
      fillRect(rgba, w, [gx, y0 * scale, 6 * scale, 12 * scale], inkRgb, 1);
      fillRect(rgba, w, [gx + 6 * scale, y0 * scale, 1 * scale, 12 * scale], inkRgb, 0.14);
    }
  }

  return { width: w, height: h, data: rgba };
}

function makeSyntheticActivationProbe(expected, override = {}) {
  const primary = authored.actions.primary;
  const alt = authored.actions.alternate;
  const bound = expected.fields.action || null;
  const enabled = expected.fields.enabled;
  const flags = enabled ? ['dir-ltr'] : ['dir-ltr', 'insensitive'];

  let postPrimary = 0;
  let postAlt = 0;
  let activateCount = 1;
  let clickedCount = 1;
  let clickedMs = [251.2];
  let dispatchMs = [];
  let dispatchedActions = [];
  let outcome = 'dispatched-bound-action';

  if (expected.activationExpectation === 'dispatch-primary') {
    postPrimary = 1;
    dispatchMs = [251.4];
    dispatchedActions = [{ actionName: primary, elapsedMs: 251.4 }];
    outcome = 'dispatched-bound-action';
  } else if (expected.activationExpectation === 'dispatch-alternate') {
    postAlt = 1;
    dispatchMs = [251.4];
    dispatchedActions = [{ actionName: alt, elapsedMs: 251.4 }];
    outcome = 'dispatched-bound-action';
  } else if (expected.activationExpectation === 'clicked-no-action') {
    outcome = 'clicked-without-action-binding';
  } else if (expected.activationExpectation === 'disabled-action-blocked') {
    outcome = 'disabled-clicked-emitted-action-blocked';
  } else if (expected.activationExpectation === 'disabled-widget-honest') {
    postPrimary = 1;
    dispatchMs = [251.4];
    dispatchedActions = [{ actionName: primary, elapsedMs: 251.4 }];
    outcome = 'disabled-programmatic-activate-dispatched-enabled-action';
  }

  return {
    capturedBeforeActivation: true,
    triggerMethod: 'Gtk.Widget.activate',
    syntheticClickedEmitted: false,
    userPointerDelivered: false,
    userKeyboardDelivered: false,
    preActivation: {
      boundActionName: bound,
      actionRegisteredInGroup: Boolean(bound),
      actionEnabledInGroup: expected.actionEnabledInGroup,
      sensitive: enabled,
      isSensitive: enabled,
      stateFlags: flags,
      cssClasses: ['text-button'],
      activateSignalCount: 0,
      clickedSignalCount: 0,
      actionHandlerCounts: { [primary]: 0, [alt]: 0 },
      totalActionDispatches: 0,
    },
    triggerWallUtc: '2026-11-30T09:00:00.000000Z',
    activateReturn: true,
    activateReturnMs: 0.25,
    timing: {
      expectedGtkTimeoutMs: 250,
      minWaitMs: 420,
      waitBudgetMs: 700,
      postSettleMs: 100,
      waitElapsedMs: 421.5,
      activateSignalMs: [0.1],
      clickedSignalMs: clickedMs,
      actionDispatchMs: dispatchMs,
      keyboardActivatingObservedMs: 0.3,
      keyboardActivatingClearedMs: 252.0,
      activeStateFlagObservedMs: null,
      activeStateFlagClearedMs: null,
      completedWithinWaitBudget: true,
    },
    observedKeyboardActivatingClass: true,
    observedActiveStateFlag: false,
    postActivation: {
      boundActionName: bound,
      sensitive: enabled,
      isSensitive: enabled,
      stateFlags: flags,
      cssClasses: ['text-button'],
      activateSignalCount: activateCount,
      clickedSignalCount: clickedCount,
      actionHandlerCounts: { [primary]: postPrimary, [alt]: postAlt },
      totalActionDispatches: dispatchedActions.length,
      dispatchedActions,
    },
    events: [],
    outcome,
    ...override,
  };
}

function writeSyntheticEvidence(root, overrides = {}, viewports = [[390, 844], [1440, 920]], scales = [1, 2]) {
  const primaryRead = {
    operation: 'Gtk.Button',
    values: { ...authored.primary },
  };
  const lowered = lowerCase(primaryRead, undefined, authored.controls);
  const pres = authored.presentation;
  const expectedBox = [pres.stagePadding, pres.stagePadding, pres.box.width, pres.box.height];

  for (const [width, height] of viewports) {
    for (const scale of scales) {
      const dir = join(root, `${width}-${scale}`);
      mkdirSync(dir, { recursive: true });
      writeFileSync(join(dir, 'read.json'), `${JSON.stringify(primaryRead, null, 2)}\n`);
      writeFileSync(join(dir, 'lowered.json'), `${JSON.stringify(lowered, null, 2)}\n`);

      const actionLogModes = {};

      for (const mode of ALL_MODES) {
        const expected = modeExpectedSpec(mode, authored);
        const ov = overrides[mode] ?? {};
        const frame = renderSyntheticButtonFrame(width, height, scale, expected, ov);
        const png = encodePng(frame.width, frame.height, frame.data);
        const pngSha = createHash('sha256').update(png).digest('hex');
        const xwd = encodeSyntheticXwd(frame.width, frame.height, frame.data);
        const xwdSha = createHash('sha256').update(xwd).digest('hex');

        writeFileSync(join(dir, `${mode}.png`), png);
        writeFileSync(join(dir, `${mode}.xwd.gz`), gzipSync(xwd, { mtime: 0 }));

        const label = expected.fields.label;
        const enabled = expected.fields.enabled;
        const action = expected.fields.action;
        const flags = enabled ? ['dir-ltr'] : ['dir-ltr', 'insensitive'];
        const metrics = syntheticLabelMetrics(label);

        const buttonState = {
          widgetClass: 'Button',
          widgetGType: 'GtkButton',
          isPlainGtkButton: true,
          cssName: 'button',
          cssClasses: ['text-button'],
          childWidgetGType: 'GtkLabel',
          childCssName: 'label',
          childText: label,
          childBounds: [metrics.x0, metrics.y0, metrics.w, metrics.h],
          childLayout: {
            ink: [0, 0, Math.max(0, metrics.w - 1), metrics.h],
            logical: [0, 0, metrics.w, metrics.h],
            offsets: [0, 0],
          },
          labelRaw: label,
          label,
          labelLength: label.length,
          hasFrame: true,
          useUnderline: false,
          canShrink: false,
          sensitive: enabled,
          isSensitive: enabled,
          focusable: true,
          canFocus: true,
          hasFocus: false,
          isFocus: false,
          stateFlags: flags,
          hasInsensitiveFlag: !enabled,
          hasFocusedFlag: false,
          hasActiveFlag: false,
          windowIsActive: false,
          initialFocusWidget: enabled ? mode : null,
          windowFocusWidget: null,
          actionNameRaw: action || null,
          action,
          actionTargetValue: null,
          actionGroupPrefix: authored.actionGroupPrefix,
          actionRegisteredInGroup: Boolean(action),
          actionEnabledInGroup: expected.actionEnabledInGroup,
          ...(ov.buttonState ?? {}),
        };

        const activationProbe = makeSyntheticActivationProbe(expected, ov.activationProbe ?? {});
        actionLogModes[mode] = activationProbe;

        const meta = {
          gtk: '4.24.1',
          backend: 'x11',
          mode,
          viewport: [width, height],
          scale,
          extractedValues: ov.extractedValues ?? expected.fields,
          buttonState,
          stageBounds: [0, 0, width, height],
          buttonBounds: expectedBox,
          buttonMeasure: {
            horizontal: { min: pres.box.width, nat: pres.box.width },
            vertical: { min: pres.box.height, nat: pres.box.height },
          },
          activationProbe,
          capture: {
            width: frame.width,
            height: frame.height,
            logicalWidth: width,
            logicalHeight: height,
            scaleFactor: scale,
            renderer: 'GskCairoRenderer',
            sha256: pngSha,
          },
          x11: { xid: '0x200001', xwdSha256: xwdSha },
        };
        writeFileSync(join(dir, `${mode}.json`), `${JSON.stringify(meta, null, 2)}\n`);
      }

      writeFileSync(
        join(dir, 'action-log.json'),
        `${JSON.stringify({
          gtk: '4.24.1',
          backend: 'x11',
          viewport: [width, height],
          scale,
          actionGroupPrefix: authored.actionGroupPrefix,
          registeredActions: [authored.actions.primary, authored.actions.alternate],
          triggerMethod: 'Gtk.Widget.activate',
          modes: actionLogModes,
        }, null, 2)}\n`,
      );
    }
  }
}

test('scoreEvidence and verifyControlActionDisplay pass on synthetic 40-frame evidence', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-action-score-ok-'));
  try {
    writeSyntheticEvidence(root);
    const report = scoreEvidence(root);
    assert.equal(report.ok, true, JSON.stringify(report.cases.map((c) => c.errors)));
    assert.equal(report.limits.scoredFrames, 40);
    assert.equal(report.cases[0].comparisons.exactSourceTargetSha256, true);
    assert.equal(report.cases[0].comparisons.exactTargetRepeatSha256, true);
    assert.equal(report.cases[0].comparisons.exactTargetActionReboundSha256, true);
    assert.equal(report.cases[0].comparisons.exactTargetUnboundSha256, true);
    assert.equal(report.cases[0].comparisons.exactDisabledVsDisabledActionSha256, true);
    assert.equal(report.cases[0].comparisons.actionControls.bindingDistinctFromDispatch, true);
    assert.equal(report.cases[0].comparisons.actionControls.rebindRoutedToAlternateWithIdenticalPresentation, true);
    assert.equal(report.cases[0].comparisons.actionControls.unboundClickedWithoutActionDispatch, true);
    assert.equal(report.cases[0].comparisons.actionControls.disabledActionBlockedDispatch, true);

    const display = verifyControlActionDisplay(root);
    assert.equal(display.ok, true);
    assert.equal(display.frames, 40);
    assert.equal(display.differences, 0);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects synthetic clicked bypass, rebind routing failure, and disabled-action dispatch', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-action-bad-action-'));
  try {
    writeSyntheticEvidence(
      root,
      {
        target: {
          activationProbe: {
            syntheticClickedEmitted: true,
            timing: {
              expectedGtkTimeoutMs: 250,
              minWaitMs: 420,
              waitBudgetMs: 700,
              postSettleMs: 100,
              waitElapsedMs: 421.5,
              activateSignalMs: [0.1],
              clickedSignalMs: [0.2],
              actionDispatchMs: [0.3],
              keyboardActivatingObservedMs: null,
              keyboardActivatingClearedMs: null,
              activeStateFlagObservedMs: null,
              activeStateFlagClearedMs: null,
              completedWithinWaitBudget: true,
            },
          },
        },
        'action-rebound': {
          activationProbe: {
            postActivation: {
              boundActionName: authored.actions.alternate,
              sensitive: true,
              isSensitive: true,
              stateFlags: ['dir-ltr'],
              cssClasses: ['text-button'],
              activateSignalCount: 1,
              clickedSignalCount: 1,
              actionHandlerCounts: { [authored.actions.primary]: 1, [authored.actions.alternate]: 0 },
              totalActionDispatches: 1,
              dispatchedActions: [{ actionName: authored.actions.primary, elapsedMs: 251.4 }],
            },
          },
        },
        'disabled-action': {
          activationProbe: {
            postActivation: {
              boundActionName: authored.actions.primary,
              sensitive: false,
              isSensitive: false,
              stateFlags: ['dir-ltr', 'insensitive'],
              cssClasses: ['text-button'],
              activateSignalCount: 1,
              clickedSignalCount: 1,
              actionHandlerCounts: { [authored.actions.primary]: 1, [authored.actions.alternate]: 0 },
              totalActionDispatches: 1,
              dispatchedActions: [{ actionName: authored.actions.primary, elapsedMs: 251.4 }],
            },
          },
        },
      },
      [[390, 844]],
      [1],
    );
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('target:synthetic-clicked-forbidden'));
    assert.ok(errs.includes('target:clicked-too-fast-for-gtk-activate'));
    assert.ok(errs.includes('action-rebound:expected-alternate-action-dispatch'));
    assert.ok(errs.includes('disabled-action:disabled-action-dispatched'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('scorer rejects blank substitution, active sentinel leak, and non-GtkButton substitution', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-action-bad-visual-'));
  try {
    writeSyntheticEvidence(
      root,
      {
        source: { buttonState: { widgetGType: 'GtkToggleButton', isPlainGtkButton: false } },
        target: { renderKind: 'blank' },
        repeat: { injectActiveSentinel: true },
      },
      [[390, 844]],
      [1],
    );
    const report = scoreEvidence(root, { writeReport: false, viewports: [[390, 844]], scales: [1] });
    assert.equal(report.ok, false);
    const errs = report.cases[0].errors;
    assert.ok(errs.includes('source:not-standalone-gtk-button'));
    assert.ok(errs.includes('target:missing-label-ink'));
    assert.ok(errs.includes('repeat:unexpected-active-or-focus-sentinel-pixels'));
    assert.ok(errs.includes('control-did-not-discriminate:target-vs-blank'));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
