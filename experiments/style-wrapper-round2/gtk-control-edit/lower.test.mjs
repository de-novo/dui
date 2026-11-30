import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';
import {
  canonical,
  changeEnabled,
  changeHint,
  changeValue,
  GTK_CONTROL_EDIT_LOSS,
  lowerCase,
  lowerDirectory,
  lowerEmptyControl,
  lowerExtracted,
  makeBlank,
  SCALES,
  VIEWPORTS,
  WEB_CONTROL_EDIT_LOSS,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function samplePrimaryInput() {
  return {
    operation: 'Gtk.Text',
    values: {
      value: authored.primary.value,
      hint: authored.primary.hint,
      enabled: authored.primary.enabled,
    },
  };
}

function sampleEmptyInput() {
  return {
    operation: 'Gtk.Text',
    values: {
      value: authored.empty.value,
      hint: authored.empty.hint,
      enabled: authored.empty.enabled,
    },
  };
}

test('lowerExtracted lowers Gtk.Text through real registry to single-line-text with single-field controls and editable residual', () => {
  const out = lowerExtracted(samplePrimaryInput());
  assert.equal(out.fact.meaning, 'control.edit');
  assert.deepEqual(out.fact.diagnostics, []);
  assert.deepEqual(out.fact.source.residual, {});

  assert.equal(out.target.operation, 'single-line-text');
  assert.deepEqual(out.target.fields, samplePrimaryInput().values);
  assert.deepEqual(out.target.platformFields, {});
  assert.deepEqual(out.target.diagnostics, []);
  assert.equal(canonical(out.repeat), canonical(out.target));

  // Single-field value control changes ONLY fields.value
  assert.equal(out.valueChanged.fields.value, authored.controls.valueChanged.value);
  assert.equal(out.valueChanged.fields.hint, authored.primary.hint);
  assert.equal(out.valueChanged.fields.enabled, authored.primary.enabled);

  // Single-field hint-while-populated control changes ONLY fields.hint
  assert.equal(out.hintChangedPopulated.fields.value, authored.primary.value);
  assert.equal(out.hintChangedPopulated.fields.hint, authored.controls.hintChanged.hint);
  assert.equal(out.hintChangedPopulated.fields.enabled, authored.primary.enabled);

  // Single-field enabled control changes ONLY fields.enabled (widget sensitivity)
  assert.equal(out.disabledPopulated.fields.value, authored.primary.value);
  assert.equal(out.disabledPopulated.fields.hint, authored.primary.hint);
  assert.equal(out.disabledPopulated.fields.enabled, false);

  // Blank controls
  assert.deepEqual(out.blank.fields, { value: '', hint: '', enabled: true });
  assert.deepEqual(out.disabledBlank.fields, { value: '', hint: '', enabled: false });

  // Editable vs sensitive: editable is a GTK platform residual, not a neutral field
  assert.equal(out.readonlyEditableFalseFact.meaning, 'control.edit');
  assert.equal('editable' in out.readonlyEditableFalseFact.fields, false);
  assert.deepEqual(out.readonlyEditableFalseFact.source.residual, { editable: false });
  assert.ok(
    out.readonlyEditableFalseFact.diagnostics.some(
      (d) => d.code === 'platform-specific-field' && d.field === 'editable',
    ),
  );
  assert.equal(out.readonlyEditableFalse.operation, 'single-line-text');
  assert.deepEqual(out.readonlyEditableFalse.fields, authored.primary);
  assert.deepEqual(out.readonlyEditableFalse.platformFields, { editable: false });

  // Cross-platform web lowering emits text-input, both loss diagnostics, and strips GTK editable residual
  for (const webPlan of [out.primaryCrossPlatformWeb, out.readonlyCrossPlatformWeb]) {
    assert.equal(webPlan.operation, 'text-input');
    assert.deepEqual(webPlan.platformFields, {});
    assert.ok(
      webPlan.diagnostics.some(
        (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_CONTROL_EDIT_LOSS,
      ),
    );
    assert.ok(
      webPlan.diagnostics.some(
        (d) => d.code === 'check-platform-semantics' && d.platform === 'web' && d.detail === WEB_CONTROL_EDIT_LOSS,
      ),
    );
  }
});

test('lowerEmptyControl produces empty-with-hint target plus hint-changed-empty and disabled-empty-hint controls', () => {
  const out = lowerEmptyControl(sampleEmptyInput());
  assert.equal(out.emptyFact.meaning, 'control.edit');
  assert.deepEqual(out.emptyFact.diagnostics, []);
  assert.equal(out.emptyTarget.operation, 'single-line-text');
  assert.deepEqual(out.emptyTarget.fields, authored.empty);

  assert.equal(out.hintChangedEmpty.fields.value, '');
  assert.equal(out.hintChangedEmpty.fields.hint, authored.controls.hintChanged.hint);
  assert.equal(out.hintChangedEmpty.fields.enabled, true);

  assert.equal(out.disabledEmptyHint.fields.value, '');
  assert.equal(out.disabledEmptyHint.fields.hint, authored.empty.hint);
  assert.equal(out.disabledEmptyHint.fields.enabled, false);
});

test('validators and mutators reject no-op edits, multiline strings, non-Gtk.Text operations, and wrong types', () => {
  const { target } = lowerExtracted(samplePrimaryInput());
  assert.throws(() => changeValue(target, authored.primary.value), /identical-source-to-itself/);
  assert.throws(() => changeHint(target, authored.primary.hint), /identical-source-to-itself/);
  assert.throws(() => changeEnabled(target, authored.primary.enabled), /identical-source-to-itself/);
  assert.throws(() => changeValue(target, 'line1\nline2'), /invalid control\.edit value/);
  assert.throws(() => changeHint(target, 'hint\rline'), /invalid control\.edit hint/);
  assert.throws(() => changeEnabled(target, 'false'), /invalid control\.edit enabled/);
  const blank = makeBlank(target);
  assert.throws(() => makeBlank(blank), /identical-source-to-itself/);
  assert.throws(
    () => lowerExtracted({ operation: 'Gtk.Entry', values: samplePrimaryInput().values }),
    /expected Gtk\.Text/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Text',
      values: { value: 'Ada', hint: 'Name', enabled: 1 },
    }),
    /enabled must be a boolean/,
  );
});

test('lowerDirectory reads read.json + read-empty.json and writes deterministic lowered.json across viewports/scales', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-control-edit-lower-'));
  try {
    for (const width of VIEWPORTS) {
      for (const scale of SCALES) {
        const dir = join(root, `${width}-${scale}`);
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, 'read.json'), JSON.stringify(samplePrimaryInput(), null, 2));
        writeFileSync(join(dir, 'read-empty.json'), JSON.stringify(sampleEmptyInput(), null, 2));
      }
    }
    const summary = lowerDirectory(root, compile());
    assert.equal(summary.cases.length, 4);
    const expected = lowerCase(samplePrimaryInput(), sampleEmptyInput());
    const written = JSON.parse(readFileSync(join(root, '390-1', 'lowered.json'), 'utf8'));
    assert.equal(canonical(written), canonical(expected));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
