import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import {
  canonical,
  dropHomogeneousPlatformField,
  flipAxis,
  GTK_AXIS_LOSS,
  lowerCase,
  lowerDirectory,
  lowerExtracted,
  lowerHomogeneousExtracted,
  repeatPlan,
  sha256Text,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function samplePrimaryExtraction() {
  return {
    operation: 'Gtk.Box.orientation',
    values: {
      axis: authored.axis,
      children: authored.children.map((child) => child.id),
      spacing: authored.spacing,
    },
  };
}

function sampleHomogeneousExtraction() {
  return {
    operation: 'Gtk.Box.orientation',
    values: {
      axis: authored.axis,
      children: authored.children.map((child) => child.id),
      spacing: authored.spacing,
      homogeneous: true,
    },
  };
}

test('source-derived Gtk.Box.orientation extracts to layout.axis and lowers to box-allocate', () => {
  const { fact, target, repeat, flipped } = lowerExtracted(samplePrimaryExtraction());
  assert.equal(fact.meaning, 'layout.axis');
  assert.equal(fact.source.platform, 'gtk');
  assert.equal(fact.source.operation, 'Gtk.Box.orientation');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.fields, {
    axis: 'horizontal',
    children: ['first', 'second', 'third'],
    spacing: 10,
  });

  assert.equal(target.operation, 'box-allocate');
  assert.equal(target.meaning, undefined);
  assert.deepEqual(target.fields, fact.fields);
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  assert.deepEqual(repeat, target);
  assert.equal(canonical(repeat), canonical(target));
  assert.equal(flipped.operation, 'box-allocate');
  assert.equal(flipped.fields.axis, 'vertical');
  assert.deepEqual(flipped.fields.children, target.fields.children);
  assert.equal(flipped.fields.spacing, target.fields.spacing);
  assert.deepEqual(flipped.falsifier, {
    kind: 'axis-flip',
    fromAxis: 'horizontal',
    toAxis: 'vertical',
  });
  assert.notEqual(sha256Text(canonical(flipped)), sha256Text(canonical(target)));
  assert.equal(target.fields.axis, 'horizontal');
  assert.equal(repeat.fields.axis, 'horizontal');
});

test('flipAxis flips both directions and repeatPlan clones without mutation', () => {
  const { target } = lowerExtracted(samplePrimaryExtraction());
  const vertical = flipAxis(target);
  const backToHorizontal = flipAxis(vertical);
  assert.equal(vertical.fields.axis, 'vertical');
  assert.equal(backToHorizontal.fields.axis, 'horizontal');
  const cloned = repeatPlan(target);
  cloned.fields.children.push('extra');
  assert.equal(target.fields.children.length, 3);
});

test('homogeneous: true becomes a platform-specific residual, drops cross-platform, and replays on gtk', () => {
  const result = lowerHomogeneousExtracted(sampleHomogeneousExtraction());
  const {
    homogeneousFact,
    homogeneousDropped,
    homogeneousReplayed,
    homogeneousCrossPlatformWeb,
  } = result;

  assert.equal(homogeneousFact.meaning, 'layout.axis');
  assert.equal('homogeneous' in homogeneousFact.fields, false);
  assert.deepEqual(homogeneousFact.source.residual, { homogeneous: true });
  assert.ok(
    homogeneousFact.diagnostics.some((d) => d.code === 'platform-specific-field' && d.field === 'homogeneous'),
  );

  assert.equal(homogeneousReplayed.operation, 'box-allocate');
  assert.deepEqual(homogeneousReplayed.platformFields, { homogeneous: true });

  assert.equal(homogeneousDropped.operation, 'box-allocate');
  assert.deepEqual(homogeneousDropped.platformFields, {});
  assert.deepEqual(homogeneousDropped.fields, homogeneousReplayed.fields);
  assert.deepEqual(homogeneousDropped.control, {
    kind: 'dropped-homogeneous',
    droppedFields: ['homogeneous'],
  });
  assert.notEqual(canonical(homogeneousDropped), canonical(homogeneousReplayed));

  assert.equal(homogeneousCrossPlatformWeb.operation, 'flex-layout');
  assert.deepEqual(homogeneousCrossPlatformWeb.platformFields, {});
  assert.ok(
    homogeneousCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_AXIS_LOSS,
    ),
  );
});

test('invalid extractions are rejected explicitly', () => {
  assert.throws(
    () => lowerExtracted({ operation: 'Gtk.Box.vertical', values: samplePrimaryExtraction().values }),
    /expected Gtk\.Box\.orientation/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Box.orientation',
      values: { axis: 'diagonal', children: ['first', 'second'], spacing: 10 },
    }),
    /unsupported layout\.axis orientation/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Box.orientation',
      values: { axis: 'horizontal', children: ['first', 'first'], spacing: 10 },
    }),
    /duplicate child id/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Box.orientation',
      values: { axis: 'horizontal', children: ['first', 'second'], spacing: -1 },
    }),
    /invalid layout\.axis spacing/,
  );
  assert.throws(
    () => lowerHomogeneousExtracted(samplePrimaryExtraction()),
    /expected homogeneous: true/,
  );
  assert.throws(
    () => dropHomogeneousPlatformField(lowerExtracted(samplePrimaryExtraction()).target),
    /expected homogeneous platform field/,
  );
});

test('lowerCase and lowerDirectory write lowered.json across all four viewport/scale directories', () => {
  const dir = mkdtempSync(join(tmpdir(), 'gtk-layout-axis-lower-'));
  try {
    const primary = samplePrimaryExtraction();
    const homogeneous = sampleHomogeneousExtraction();
    const single = lowerCase(primary, homogeneous);
    assert.equal(single.hashes.repeat, single.hashes.target);
    assert.notEqual(single.hashes.flipped, single.hashes.target);
    assert.notEqual(single.hashes.homogeneousDropped, single.hashes.homogeneousReplayed);

    for (const width of [390, 1440]) {
      for (const scale of [1, 2]) {
        const sub = join(dir, `${width}-${scale}`);
        mkdirSync(sub, { recursive: true });
        writeFileSync(join(sub, 'read.json'), `${JSON.stringify(primary, null, 2)}\n`);
        writeFileSync(join(sub, 'read-homogeneous.json'), `${JSON.stringify(homogeneous, null, 2)}\n`);
      }
    }
    const summary = lowerDirectory(dir);
    assert.equal(summary.cases.length, 4);
    for (const width of [390, 1440]) {
      for (const scale of [1, 2]) {
        const written = JSON.parse(readFileSync(join(dir, `${width}-${scale}`, 'lowered.json'), 'utf8'));
        assert.equal(written.hashes.target, single.hashes.target);
        assert.equal(written.hashes.flipped, single.hashes.flipped);
        assert.equal(written.hashes.homogeneousDropped, single.hashes.homogeneousDropped);
        assert.equal(written.hashes.homogeneousReplayed, single.hashes.homogeneousReplayed);
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
