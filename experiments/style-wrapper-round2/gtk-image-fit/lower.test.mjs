import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';
import { generateAssets } from './generate-assets.mjs';
import {
  canonical,
  changeAsset,
  changeFit,
  GTK_IMAGE_FIT_LOSS,
  lowerCase,
  lowerDirectory,
  lowerExtracted,
  lowerSmallControl,
  SCALES,
  VIEWPORTS,
  WEB_IMAGE_FIT_LOSS,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function samplePrimaryInput() {
  return {
    operation: 'Gtk.Picture.content-fit',
    values: {
      asset: authored.primary.asset,
      fit: authored.primary.fit,
      intrinsicSize: structuredClone(authored.primary.intrinsicSize),
    },
  };
}

function sampleSmallInput() {
  return {
    operation: 'Gtk.Picture.content-fit',
    values: {
      asset: authored.small.asset,
      fit: authored.small.fit,
      intrinsicSize: structuredClone(authored.small.intrinsicSize),
    },
  };
}

test('archived input PNG assets match deterministic generator and authored.json digests', () => {
  const generated = generateAssets(join(here, 'authored.json'), here, { write: false });
  for (const [key, spec] of Object.entries(authored.assets)) {
    const fileBytes = readFileSync(join(here, spec.file));
    const fileSha = createHash('sha256').update(fileBytes).digest('hex');
    assert.equal(fileSha, spec.sha256, `disk PNG digest mismatch for ${key}`);
    assert.equal(generated[key].sha256, spec.sha256, `generated PNG digest mismatch for ${key}`);
    assert.equal(generated[key].assetId, spec.assetId, `assetId mismatch for ${key}`);
  }
});

test('lowerExtracted lowers Gtk.Picture.content-fit through real registry to paint-picture with single-field controls', () => {
  const out = lowerExtracted(samplePrimaryInput());
  assert.equal(out.fact.meaning, 'image.fit');
  assert.deepEqual(out.fact.diagnostics, []);
  assert.deepEqual(out.fact.source.residual, {});

  assert.equal(out.target.operation, 'paint-picture');
  assert.deepEqual(out.target.fields, samplePrimaryInput().values);
  assert.deepEqual(out.target.platformFields, {});
  assert.deepEqual(out.target.diagnostics, []);

  assert.equal(canonical(out.repeat), canonical(out.target));

  // Single-field fit controls change ONLY fields.fit
  for (const [plan, expectedFit] of [
    [out.fitCover, 'cover'],
    [out.fitFill, 'fill'],
    [out.fitScaleDown, 'scale-down'],
  ]) {
    assert.equal(plan.operation, 'paint-picture');
    assert.equal(plan.fields.fit, expectedFit);
    assert.equal(plan.fields.asset, authored.primary.asset);
    assert.deepEqual(plan.fields.intrinsicSize, authored.primary.intrinsicSize);
  }

  // Single-field asset control changes ONLY fields.asset (preserving fit and intrinsicSize)
  assert.equal(out.assetSwapped.fields.asset, authored.controls.assetSwapped.asset);
  assert.equal(out.assetSwapped.fields.fit, authored.primary.fit);
  assert.deepEqual(out.assetSwapped.fields.intrinsicSize, authored.primary.intrinsicSize);

  // Cross-platform web lowering emits replaced-image and GTK + web loss diagnostics
  assert.equal(out.primaryCrossPlatformWeb.operation, 'replaced-image');
  assert.deepEqual(out.primaryCrossPlatformWeb.platformFields, {});
  assert.ok(
    out.primaryCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_IMAGE_FIT_LOSS,
    ),
  );
  assert.ok(
    out.primaryCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'web' && d.detail === WEB_IMAGE_FIT_LOSS,
    ),
  );
});

test('lowerSmallControl produces scale-down target plus contain, cover, and fill controls', () => {
  const out = lowerSmallControl(sampleSmallInput());
  assert.equal(out.smallFact.meaning, 'image.fit');
  assert.deepEqual(out.smallFact.diagnostics, []);
  assert.equal(out.smallTarget.operation, 'paint-picture');
  assert.equal(out.smallTarget.fields.fit, 'scale-down');
  assert.equal(out.smallContain.fields.fit, 'contain');
  assert.equal(out.smallCover.fields.fit, 'cover');
  assert.equal(out.smallFill.fields.fit, 'fill');
  for (const plan of [out.smallContain, out.smallCover, out.smallFill]) {
    assert.equal(plan.fields.asset, authored.small.asset);
    assert.deepEqual(plan.fields.intrinsicSize, authored.small.intrinsicSize);
  }
});

test('registry routes extra GTK-only fields to source.residual and strips them on cross-platform lowering', () => {
  const registry = compile();
  const fact = registry.extract({
    platform: 'gtk',
    operation: 'Gtk.Picture.content-fit',
    values: {
      ...samplePrimaryInput().values,
      canShrink: false,
    },
    location: { file: 'source.ui', line: 19 },
  });
  assert.equal(fact.meaning, 'image.fit');
  assert.equal('canShrink' in fact.fields, false);
  assert.deepEqual(fact.source.residual, { canShrink: false });
  assert.ok(fact.diagnostics.some((d) => d.code === 'platform-specific-field' && d.field === 'canShrink'));

  const gtkPlan = registry.lower(fact, 'gtk');
  assert.deepEqual(gtkPlan.platformFields, { canShrink: false });
  const webPlan = registry.lower(fact, 'web');
  assert.deepEqual(webPlan.platformFields, {});
});

test('validators and mutators reject no-op edits, unsupported fit modes (none), path-like assets, and bad sizes', () => {
  const { target } = lowerExtracted(samplePrimaryInput());
  assert.throws(() => changeFit(target, authored.primary.fit), /identical-source-to-itself/);
  assert.throws(() => changeAsset(target, authored.primary.asset), /identical-source-to-itself/);
  assert.throws(() => changeFit(target, 'none'), /unsupported GTK image\.fit value/);
  assert.throws(() => changeAsset(target, '/tmp/wide-large.png'), /stable "<key>#<sha16>"/);
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Picture.content-fit',
      values: { ...samplePrimaryInput().values, intrinsicSize: { width: 0, height: 192 } },
    }),
    /positive integer/,
  );
});

test('lowerDirectory reads read.json + read-small.json and writes deterministic lowered.json across viewports/scales', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-image-fit-lower-'));
  try {
    for (const width of VIEWPORTS) {
      for (const scale of SCALES) {
        const dir = join(root, `${width}-${scale}`);
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, 'read.json'), JSON.stringify(samplePrimaryInput(), null, 2));
        writeFileSync(join(dir, 'read-small.json'), JSON.stringify(sampleSmallInput(), null, 2));
      }
    }
    const summary = lowerDirectory(root);
    assert.equal(summary.cases.length, 4);
    const expected = lowerCase(samplePrimaryInput(), sampleSmallInput());
    const written = JSON.parse(readFileSync(join(root, '390-1', 'lowered.json'), 'utf8'));
    assert.equal(canonical(written), canonical(expected));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
