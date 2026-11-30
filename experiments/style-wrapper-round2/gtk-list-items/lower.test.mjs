import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';
import {
  canonical,
  emptyPlan,
  GTK_LIST_ITEMS_LOSS,
  lowerCase,
  lowerDirectory,
  lowerExtracted,
  rekeyPlan,
  reorderPlan,
  SCALES,
  VIEWPORTS,
  WEB_LIST_ITEMS_LOSS,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function samplePrimaryInput() {
  return {
    operation: 'Gtk.ListView',
    values: {
      items: [...authored.primary.items],
      keys: [...authored.primary.keys],
    },
  };
}

test('lowerExtracted lowers Gtk.ListView through real registry to list-rows with repeat, reorder, rekey, empty, and web cross-platform loss', () => {
  const out = lowerExtracted(samplePrimaryInput());
  assert.equal(out.fact.meaning, 'list.items');
  assert.deepEqual(out.fact.diagnostics, []);
  assert.deepEqual(out.fact.source.residual, {});

  assert.equal(out.target.operation, 'list-rows');
  assert.deepEqual(out.target.fields, samplePrimaryInput().values);
  assert.deepEqual(out.target.platformFields, {});
  assert.deepEqual(out.target.diagnostics, []);
  assert.equal(canonical(out.repeat), canonical(out.target));

  // Discriminating reorder swaps rows 1 and 2 while preserving both (key, item) identities.
  assert.deepEqual(out.reordered.fields.items, ['North', 'Oak', 'Export Archive 2026', 'Cedar Report']);
  assert.deepEqual(out.reordered.fields.keys, ['rec-71', 'rec-88', 'rec-42', 'rec-19']);
  assert.deepEqual(out.reordered.control.movedKeys, ['rec-88', 'rec-42']);
  assert.deepEqual(out.reordered.control.fixedKeys, ['rec-71', 'rec-19']);

  // Rekeyed keeps items identical while changing all logical keys.
  assert.deepEqual(out.rekeyed.fields.items, authored.primary.items);
  assert.deepEqual(out.rekeyed.fields.keys, authored.controls.rekeyedKeys);

  // Empty falsifier clears items and keys.
  assert.deepEqual(out.empty.fields, { items: [], keys: [] });

  // Cross-platform web lowering emits list-boxes and both loss strings.
  assert.equal(out.primaryCrossPlatformWeb.operation, 'list-boxes');
  assert.deepEqual(out.primaryCrossPlatformWeb.platformFields, {});
  assert.ok(
    out.primaryCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'gtk' && d.detail === GTK_LIST_ITEMS_LOSS,
    ),
  );
  assert.ok(
    out.primaryCrossPlatformWeb.diagnostics.some(
      (d) => d.code === 'check-platform-semantics' && d.platform === 'web' && d.detail === WEB_LIST_ITEMS_LOSS,
    ),
  );
});

test('registry carries GTK-only residual on gtk lowering and strips it on web lowering', () => {
  const registry = compile();
  const fact = registry.extract({
    platform: 'gtk',
    operation: 'Gtk.ListView',
    values: {
      ...samplePrimaryInput().values,
      selectionModel: 'GtkNoSelection',
    },
    location: { file: 'source.ui', line: 14 },
  });
  assert.equal(fact.meaning, 'list.items');
  assert.deepEqual(fact.source.residual, { selectionModel: 'GtkNoSelection' });
  assert.ok(fact.diagnostics.some((d) => d.code === 'platform-specific-field' && d.field === 'selectionModel'));
  const gtkPlan = registry.lower(fact, 'gtk');
  assert.deepEqual(gtkPlan.platformFields, { selectionModel: 'GtkNoSelection' });
  const webPlan = registry.lower(fact, 'web');
  assert.equal(webPlan.operation, 'list-boxes');
  assert.deepEqual(webPlan.platformFields, {});
});

test('validators and mutators reject no-op reorders, duplicate keys, mismatched lengths, multiline values, and non-Gtk.ListView ops', () => {
  const { target } = lowerExtracted(samplePrimaryInput());
  assert.throws(() => reorderPlan(target, [0, 1, 2, 3]), /identical-source-to-itself/);
  assert.throws(() => reorderPlan(target, [0, 1, 1, 3]), /invalid reorder permutation/);
  assert.throws(() => rekeyPlan(target, authored.primary.keys), /identical-source-to-itself/);
  assert.throws(() => rekeyPlan(target, ['alt-71', 'alt-71', 'alt-88', 'alt-19']), /duplicate key/);
  assert.throws(() => rekeyPlan(target, ['rec-71', 'alt-42', 'alt-88', 'alt-19']), /did not change/);
  assert.throws(() => emptyPlan(emptyPlan(target)), /identical-source-to-itself/);
  assert.throws(
    () => lowerExtracted({ operation: 'Gtk.ListBox', values: samplePrimaryInput().values }),
    /expected Gtk\.ListView/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.ListView',
      values: { items: ['A', 'B'], keys: ['k1'] },
    }),
    /length/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.ListView',
      values: { items: ['A\nB'], keys: ['k1'] },
    }),
    /single-line/,
  );
});

test('lowerDirectory reads read.json and writes deterministic lowered.json across viewports and scales', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-list-items-lower-'));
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
