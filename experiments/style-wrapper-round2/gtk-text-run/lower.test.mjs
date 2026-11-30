import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import {
  canonical,
  changeDirection,
  changeFontFamily,
  changeFontSize,
  changeLanguage,
  changeText,
  GTK_TEXT_RUN_LOSS,
  lowerCase,
  lowerDirectory,
  lowerExtracted,
  lowerNeutralControl,
  SCALES,
  VIEWPORTS,
  WEB_TEXT_RUN_LOSS,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function samplePrimaryInput() {
  return {
    operation: 'Gtk.Label',
    values: structuredClone(authored.primary),
  };
}

function sampleNeutralInput() {
  return {
    operation: 'Gtk.Label',
    values: structuredClone(authored.neutral),
  };
}

test('lowerExtracted lowers Gtk.Label through real registry to pango-layout with all single-field controls', () => {
  const out = lowerExtracted(samplePrimaryInput());
  assert.equal(out.fact.meaning, 'text.run');
  assert.deepEqual(out.fact.diagnostics, []);
  assert.deepEqual(out.fact.source.residual, {});

  assert.equal(out.target.operation, 'pango-layout');
  assert.deepEqual(out.target.fields, authored.primary);
  assert.deepEqual(out.target.platformFields, {});
  assert.deepEqual(out.target.diagnostics, []);

  assert.equal(canonical(out.repeat), canonical(out.target));

  // Each single-field control changes ONLY its designated field
  assert.equal(out.textChanged.fields.text, authored.controls.textChanged.text);
  assert.deepEqual(out.textChanged.fields.font, authored.primary.font);
  assert.equal(out.textChanged.fields.language, authored.primary.language);
  assert.equal(out.textChanged.fields.direction, authored.primary.direction);

  assert.equal(out.fontSize.fields.font.size, authored.controls.fontSize.size);
  assert.equal(out.fontSize.fields.font.family, authored.primary.font.family);
  assert.equal(out.fontSize.fields.text, authored.primary.text);

  assert.equal(out.fontFallback.fields.font.family, authored.controls.fontFallback.family);
  assert.equal(out.fontFallback.fields.font.size, authored.primary.font.size);
  assert.equal(out.fontFallback.fields.text, authored.primary.text);

  assert.equal(out.languageChanged.fields.language, authored.controls.languageChanged.language);
  assert.equal(out.languageChanged.fields.text, authored.primary.text);
  assert.deepEqual(out.languageChanged.fields.font, authored.primary.font);
  assert.equal(out.languageChanged.fields.direction, authored.primary.direction);

  assert.equal(out.directionRtlAuto.fields.direction, 'rtl');
  assert.deepEqual(out.directionRtlAuto.platformFields, {});

  // Explicit auto_dir=false passes through registry as a platform-specific residual
  assert.equal(out.directionRtlExplicitFact.meaning, 'text.run');
  assert.deepEqual(out.directionRtlExplicitFact.source.residual, { pangoAutoDir: false });
  assert.equal('pangoAutoDir' in out.directionRtlExplicitFact.fields, false);
  assert.ok(
    out.directionRtlExplicitFact.diagnostics.some(
      (d) => d.code === 'platform-specific-field' && d.field === 'pangoAutoDir',
    ),
  );
  assert.equal(out.directionRtlExplicit.fields.direction, 'rtl');
  assert.deepEqual(out.directionRtlExplicit.platformFields, { pangoAutoDir: false });
  assert.deepEqual(out.directionRtlExplicitWeb.platformFields, {});
  assert.equal(out.directionRtlExplicitWeb.operation, 'shape-text');

  // Cross-platform web lowering carries GTK and web loss strings
  assert.equal(out.primaryCrossPlatformWeb.operation, 'shape-text');
  assert.ok(
    out.primaryCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_TEXT_RUN_LOSS,
    ),
  );
  assert.ok(
    out.primaryCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'web' && d.detail === WEB_TEXT_RUN_LOSS,
    ),
  );
});

test('lowerNeutralControl produces neutral ltr target and rtl single-field flip', () => {
  const out = lowerNeutralControl(sampleNeutralInput());
  assert.equal(out.neutralTarget.operation, 'pango-layout');
  assert.equal(out.neutralTarget.fields.direction, 'ltr');
  assert.equal(out.neutralRtl.fields.direction, 'rtl');
  assert.equal(out.neutralRtl.fields.text, authored.neutral.text);
  assert.deepEqual(out.neutralRtl.platformFields, {});
});

test('mutators reject no-op edits and invalid field values', () => {
  const { target } = lowerExtracted(samplePrimaryInput());
  assert.throws(() => changeText(target, authored.primary.text), /identical-source-to-itself/);
  assert.throws(() => changeFontSize(target, authored.primary.font.size), /identical-source-to-itself/);
  assert.throws(() => changeFontFamily(target, authored.primary.font.family), /identical-source-to-itself/);
  assert.throws(() => changeLanguage(target, authored.primary.language), /identical-source-to-itself/);
  assert.throws(() => changeDirection(target, authored.primary.direction), /identical-source-to-itself/);
  assert.throws(() => changeLanguage(target, 'not a valid tag!'), /invalid text\.run language tag/);
  assert.throws(() => changeFontSize(target, 0), /positive finite number/);
  assert.throws(() => changeDirection(target, 'ttb'), /unsupported text\.run direction/);
});

test('lowerDirectory writes deterministic lowered.json across all viewports and scales', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'gtk-text-run-lower-'));
  try {
    for (const width of VIEWPORTS) {
      for (const scale of SCALES) {
        const sub = join(tmp, `${width}-${scale}`);
        mkdirSync(sub, { recursive: true });
        writeFileSync(join(sub, 'read.json'), `${JSON.stringify(samplePrimaryInput(), null, 2)}\n`);
        writeFileSync(join(sub, 'read-neutral.json'), `${JSON.stringify(sampleNeutralInput(), null, 2)}\n`);
      }
    }
    const summary = lowerDirectory(tmp);
    assert.equal(summary.cases.length, 4);
    const direct = lowerCase(samplePrimaryInput(), sampleNeutralInput());
    for (const width of VIEWPORTS) {
      for (const scale of SCALES) {
        const stored = JSON.parse(readFileSync(join(tmp, `${width}-${scale}`, 'lowered.json'), 'utf8'));
        assert.equal(canonical(stored), canonical(direct));
      }
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});
