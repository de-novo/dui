import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import {
  canonical,
  dropMeasureOverlayPlatformField,
  GTK_OVERLAY_LOSS,
  lowerCase,
  lowerDirectory,
  lowerExtracted,
  lowerMeasureControl,
  reorderOverlayLayers,
  repeatPlan,
  sha256Text,
  shiftOverlayChild,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function samplePrimaryExtraction() {
  return {
    operation: 'Gtk.Overlay',
    values: {
      children: authored.primary.children,
      alignment: authored.primary.alignment,
      offsets: authored.primary.offsets,
      childClip: authored.primary.childClip,
    },
  };
}

function sampleMeasureFalseExtraction() {
  return {
    operation: 'Gtk.Overlay',
    values: {
      children: authored.measureControl.children,
      alignment: authored.measureControl.alignment,
      offsets: authored.measureControl.offsets,
      childClip: authored.measureControl.childClip,
    },
  };
}

function sampleMeasureTrueExtraction() {
  return {
    operation: 'Gtk.Overlay',
    values: {
      children: authored.measureControl.children,
      alignment: authored.measureControl.alignment,
      offsets: authored.measureControl.offsets,
      childClip: authored.measureControl.childClip,
      measureOverlay: authored.measureControl.measureTrue,
    },
  };
}

test('source-derived Gtk.Overlay extracts to layout.overlay and lowers to overlay-child with controls', () => {
  const { fact, target, repeat, reordered, shifted, primaryCrossPlatformWeb } = lowerExtracted(
    samplePrimaryExtraction(),
  );
  assert.equal(fact.meaning, 'layout.overlay');
  assert.equal(fact.source.platform, 'gtk');
  assert.equal(fact.source.operation, 'Gtk.Overlay');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.source.residual, {});
  assert.deepEqual(fact.fields, samplePrimaryExtraction().values);

  assert.equal(target.operation, 'overlay-child');
  assert.equal(target.meaning, undefined);
  assert.deepEqual(target.fields, fact.fields);
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));

  assert.deepEqual(repeat, target);
  assert.equal(canonical(repeat), canonical(target));

  assert.deepEqual(reordered.fields.children, ['base', 'front', 'mid']);
  assert.deepEqual(reordered.fields.alignment, target.fields.alignment);
  assert.deepEqual(reordered.fields.offsets, target.fields.offsets);
  assert.equal(reordered.fields.childClip, target.fields.childClip);
  assert.equal(reordered.falsifier.kind, 'layer-reorder');
  assert.notEqual(sha256Text(canonical(reordered)), sha256Text(canonical(target)));

  assert.deepEqual(shifted.fields.children, target.fields.children);
  assert.equal(shifted.fields.alignment.front, 'topEnd');
  assert.deepEqual(shifted.fields.offsets.front, { start: 0, top: 8, end: 6, bottom: 0 });
  assert.equal(shifted.falsifier.kind, 'alignment-offset-shift');
  assert.notEqual(sha256Text(canonical(shifted)), sha256Text(canonical(target)));
  assert.notEqual(sha256Text(canonical(shifted)), sha256Text(canonical(reordered)));

  assert.equal(primaryCrossPlatformWeb.operation, 'positioned-box');
  assert.ok(
    primaryCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_OVERLAY_LOSS,
    ),
  );
});

test('repeatPlan and control helpers do not mutate input plans', () => {
  const { target } = lowerExtracted(samplePrimaryExtraction());
  const cloned = repeatPlan(target);
  cloned.fields.children.push('extra');
  assert.equal(target.fields.children.length, 3);

  const reordered = reorderOverlayLayers(target);
  assert.deepEqual(target.fields.children, ['base', 'mid', 'front']);
  assert.deepEqual(reordered.fields.children, ['base', 'front', 'mid']);

  const shifted = shiftOverlayChild(target, authored.shiftedControl);
  assert.equal(target.fields.alignment.front, 'bottomEnd');
  assert.equal(shifted.fields.alignment.front, 'topEnd');
});

test('measureOverlay becomes a platform-specific residual, drops cross-platform, and replays on gtk', () => {
  const result = lowerMeasureControl(sampleMeasureFalseExtraction(), sampleMeasureTrueExtraction());
  const {
    measureFalseFact,
    measureFalseTarget,
    measureTrueFact,
    measureTrueDropped,
    measureTrueReplayed,
    measureTrueCrossPlatformWeb,
  } = result;

  assert.deepEqual(measureFalseFact.diagnostics, []);
  assert.deepEqual(measureFalseTarget.platformFields, {});

  assert.equal(measureTrueFact.meaning, 'layout.overlay');
  assert.equal('measureOverlay' in measureTrueFact.fields, false);
  assert.deepEqual(measureTrueFact.source.residual, { measureOverlay: ['wide'] });
  assert.ok(
    measureTrueFact.diagnostics.some((d) => d.code === 'platform-specific-field' && d.field === 'measureOverlay'),
  );

  assert.equal(measureTrueReplayed.operation, 'overlay-child');
  assert.deepEqual(measureTrueReplayed.platformFields, { measureOverlay: ['wide'] });

  assert.equal(measureTrueDropped.operation, 'overlay-child');
  assert.deepEqual(measureTrueDropped.platformFields, {});
  assert.deepEqual(measureTrueDropped.fields, measureFalseTarget.fields);
  assert.deepEqual(measureTrueDropped.control, {
    kind: 'dropped-measure-overlay',
    droppedFields: ['measureOverlay'],
  });
  assert.notEqual(canonical(measureTrueDropped), canonical(measureTrueReplayed));

  assert.equal(measureTrueCrossPlatformWeb.operation, 'positioned-box');
  assert.deepEqual(measureTrueCrossPlatformWeb.platformFields, {});
  assert.ok(
    measureTrueCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_OVERLAY_LOSS,
    ),
  );
});

test('invalid extractions and no-op controls are rejected explicitly', () => {
  assert.throws(
    () => lowerExtracted({ operation: 'Gtk.Box.orientation', values: samplePrimaryExtraction().values }),
    /expected Gtk\.Overlay/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Overlay',
      values: { ...samplePrimaryExtraction().values, children: ['base', 'mid'] },
    }),
    /at least two overlay children/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Overlay',
      values: {
        ...samplePrimaryExtraction().values,
        alignment: { base: 'fill', mid: 'diagonal', front: 'bottomEnd' },
      },
    }),
    /unsupported layout\.overlay alignment/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.Overlay',
      values: {
        ...samplePrimaryExtraction().values,
        offsets: {
          ...samplePrimaryExtraction().values.offsets,
          mid: { start: -4, top: 14, end: 0, bottom: 0 },
        },
      },
    }),
    /invalid layout\.overlay offset/,
  );
  assert.throws(
    () => lowerMeasureControl(sampleMeasureFalseExtraction(), {
      operation: 'Gtk.Overlay',
      values: { ...sampleMeasureFalseExtraction().values, measureOverlay: ['base'] },
    }),
    /not an overlay child/,
  );
  assert.throws(
    () => dropMeasureOverlayPlatformField(lowerExtracted(samplePrimaryExtraction()).target),
    /expected measureOverlay platform field/,
  );
});

test('lowerCase and lowerDirectory write lowered.json across all four viewport/scale directories', () => {
  const dir = mkdtempSync(join(tmpdir(), 'gtk-layout-overlay-lower-'));
  try {
    const primary = samplePrimaryExtraction();
    const mf = sampleMeasureFalseExtraction();
    const mt = sampleMeasureTrueExtraction();
    const single = lowerCase(primary, mf, mt);
    assert.equal(single.hashes.repeat, single.hashes.target);
    assert.notEqual(single.hashes.reordered, single.hashes.target);
    assert.notEqual(single.hashes.shifted, single.hashes.target);
    assert.notEqual(single.hashes.measureTrueDropped, single.hashes.measureTrueReplayed);

    for (const width of [390, 1440]) {
      for (const scale of [1, 2]) {
        const sub = join(dir, `${width}-${scale}`);
        mkdirSync(sub, { recursive: true });
        writeFileSync(join(sub, 'read.json'), `${JSON.stringify(primary, null, 2)}\n`);
        writeFileSync(join(sub, 'read-measure-false.json'), `${JSON.stringify(mf, null, 2)}\n`);
        writeFileSync(join(sub, 'read-measure-true.json'), `${JSON.stringify(mt, null, 2)}\n`);
      }
    }
    const summary = lowerDirectory(dir);
    assert.equal(summary.cases.length, 4);
    for (const width of [390, 1440]) {
      for (const scale of [1, 2]) {
        const written = JSON.parse(readFileSync(join(dir, `${width}-${scale}`, 'lowered.json'), 'utf8'));
        assert.equal(written.hashes.target, single.hashes.target);
        assert.equal(written.hashes.reordered, single.hashes.reordered);
        assert.equal(written.hashes.shifted, single.hashes.shifted);
        assert.equal(written.hashes.measureTrueDropped, single.hashes.measureTrueDropped);
        assert.equal(written.hashes.measureTrueReplayed, single.hashes.measureTrueReplayed);
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
