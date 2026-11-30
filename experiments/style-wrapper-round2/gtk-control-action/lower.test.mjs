import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';
import {
  canonical,
  changeAction,
  changeEnabled,
  changeLabel,
  GTK_CONTROL_ACTION_LOSS,
  lowerCase,
  lowerDirectory,
  lowerExtracted,
  SCALES,
  VIEWPORTS,
  WEB_CONTROL_ACTION_LOSS,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function samplePrimaryInput() {
  return {
    operation: 'Gtk.Button',
    values: {
      label: authored.primary.label,
      enabled: authored.primary.enabled,
      action: authored.primary.action,
    },
  };
}

test('lowerExtracted lowers Gtk.Button through real registry to button with single-field controls and actionEnabled residual', () => {
  const out = lowerExtracted(samplePrimaryInput());
  assert.equal(out.fact.meaning, 'control.action');
  assert.deepEqual(out.fact.diagnostics, []);
  assert.deepEqual(out.fact.source.residual, {});

  assert.equal(out.target.operation, 'button');
  assert.deepEqual(out.target.fields, samplePrimaryInput().values);
  assert.deepEqual(out.target.platformFields, {});
  assert.deepEqual(out.target.diagnostics, []);
  assert.equal(canonical(out.repeat), canonical(out.target));

  // Single-field label control changes ONLY fields.label
  assert.equal(out.labelChanged.fields.label, authored.controls.labelChanged.label);
  assert.equal(out.labelChanged.fields.enabled, authored.primary.enabled);
  assert.equal(out.labelChanged.fields.action, authored.primary.action);

  // Single-field action rebind changes ONLY fields.action
  assert.equal(out.actionRebound.fields.label, authored.primary.label);
  assert.equal(out.actionRebound.fields.enabled, authored.primary.enabled);
  assert.equal(out.actionRebound.fields.action, authored.controls.actionRebound.action);

  // Single-field unbound control clears ONLY fields.action
  assert.equal(out.unbound.fields.label, authored.primary.label);
  assert.equal(out.unbound.fields.enabled, authored.primary.enabled);
  assert.equal(out.unbound.fields.action, '');

  // Single-field enabled control changes ONLY fields.enabled
  assert.equal(out.disabled.fields.label, authored.primary.label);
  assert.equal(out.disabled.fields.enabled, false);
  assert.equal(out.disabled.fields.action, authored.primary.action);

  // Blank controls
  assert.deepEqual(out.blank.fields, { label: '', enabled: true, action: authored.primary.action });
  assert.deepEqual(out.disabledBlank.fields, { label: '', enabled: false, action: authored.primary.action });

  // GAction-level disable carries actionEnabled as a GTK platform residual
  assert.equal(out.disabledActionFact.meaning, 'control.action');
  assert.equal('actionEnabled' in out.disabledActionFact.fields, false);
  assert.deepEqual(out.disabledActionFact.source.residual, { actionEnabled: false });
  assert.ok(
    out.disabledActionFact.diagnostics.some(
      (d) => d.code === 'platform-specific-field' && d.field === 'actionEnabled',
    ),
  );
  assert.equal(out.disabledAction.operation, 'button');
  assert.deepEqual(out.disabledAction.fields, out.disabled.fields);
  assert.deepEqual(out.disabledAction.platformFields, { actionEnabled: false });

  // Cross-platform web lowering emits button, both loss diagnostics, and strips GTK actionEnabled residual
  for (const webPlan of [out.primaryCrossPlatformWeb, out.disabledActionCrossPlatformWeb]) {
    assert.equal(webPlan.operation, 'button');
    assert.deepEqual(webPlan.platformFields, {});
    assert.ok(
      webPlan.diagnostics.some(
        (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_CONTROL_ACTION_LOSS,
      ),
    );
    assert.ok(
      webPlan.diagnostics.some(
        (d) => d.code === 'check-platform-semantics' && d.platform === 'web' && d.detail === WEB_CONTROL_ACTION_LOSS,
      ),
    );
  }
});

test('validators and mutators reject no-op edits, multiline strings, malformed actions, non-Gtk.Button ops, and wrong types', () => {
  const { target } = lowerExtracted(samplePrimaryInput());
  assert.throws(() => changeLabel(target, authored.primary.label), /identical-source-to-itself/);
  assert.throws(() => changeEnabled(target, authored.primary.enabled), /identical-source-to-itself/);
  assert.throws(() => changeAction(target, authored.primary.action), /identical-source-to-itself/);
  assert.throws(() => changeLabel(target, 'line1\nline2'), /invalid control\.action label/);
  assert.throws(() => changeEnabled(target, 'false'), /invalid control\.action enabled/);
  assert.throws(() => changeAction(target, 'no-prefix-dot'), /invalid control\.action action/);
  assert.throws(() => changeAction(target, 'probe.bad\nname'), /invalid control\.action action/);
  assert.throws(
    () => lowerExtracted({ operation: 'Gtk.ToggleButton', values: samplePrimaryInput().values }),
    /expected Gtk\.Button/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Button',
      values: { label: 'Save', enabled: 1, action: 'probe.counter-primary' },
    }),
    /enabled must be a boolean/,
  );
});

test('lowerDirectory reads read.json and writes deterministic lowered.json across viewports/scales', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-action-lower-'));
  try {
    for (const width of VIEWPORTS) {
      for (const scale of SCALES) {
        const dir = join(root, `${width}-${scale}`);
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, 'read.json'), JSON.stringify(samplePrimaryInput(), null, 2));
      }
    }
    const summary = lowerDirectory(root, compile());
    assert.equal(summary.cases.length, 4);
    const expected = lowerCase(samplePrimaryInput());
    const written = JSON.parse(readFileSync(join(root, '390-1', 'lowered.json'), 'utf8'));
    assert.equal(canonical(written), canonical(expected));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
