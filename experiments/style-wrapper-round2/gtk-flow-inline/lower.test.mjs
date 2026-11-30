import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from '../../platform-style-rules/registry.mjs';
import {
  canonical,
  lowerDirectory,
  lowerExtracted,
  moveAnchor,
  repeatPlan,
  sha256Text,
} from './lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const authored = JSON.parse(readFileSync(join(here, 'authored.json'), 'utf8'));

function sampleExtraction() {
  return {
    operation: 'Gtk.TextView.anchor',
    values: {
      runs: authored.insertions.map((entry) => (
        entry.type === 'text'
          ? { kind: 'text', text: entry.text }
          : { kind: 'anchor', widget: entry.widgetId }
      )),
      direction: authored.direction,
    },
  };
}

test('source-derived runs and direction extract to flow.inline and lower to text-child-anchor', () => {
  const { fact, target, repeat, moved, hashes } = lowerExtracted(sampleExtraction());
  assert.equal(fact.meaning, 'flow.inline');
  assert.equal(fact.source.platform, 'gtk');
  assert.equal(fact.source.operation, 'Gtk.TextView.anchor');
  assert.deepEqual(fact.diagnostics, []);
  assert.deepEqual(fact.fields.direction, 'ltr');
  assert.deepEqual(fact.fields.runs, [
    { kind: 'text', text: 'Left ' },
    { kind: 'anchor', widget: 'chip' },
    { kind: 'text', text: ' Right ' },
  ]);

  assert.equal(target.operation, 'text-child-anchor');
  assert.equal(target.meaning, undefined);
  assert.deepEqual(target.fields, fact.fields);
  assert.deepEqual(target.platformFields, {});
  assert.deepEqual(target.diagnostics, []);
  assert.notEqual(canonical(fact), canonical(target));
  assert.notEqual(hashes.fact, hashes.target);
  assert.equal(hashes.repeat, hashes.target);
  assert.notEqual(hashes.moved, hashes.target);
  assert.deepEqual(repeat, target);
  assert.equal(moved.operation, 'text-child-anchor');
});

test('regression: moved-anchor falsifier and repeat control differ at the plan level', () => {
  const { fact, target, repeat, moved, hashes } = lowerExtracted(sampleExtraction());

  assert.equal(canonical(repeat), canonical(target));
  assert.equal(hashes.repeat, hashes.target);
  assert.equal(
    repeat.fields.runs.findIndex((run) => run.kind === 'anchor'),
    1,
  );

  assert.notEqual(canonical(moved), canonical(repeat));
  assert.notEqual(canonical(moved), canonical(target));
  assert.notEqual(hashes.moved, hashes.repeat);
  assert.notEqual(hashes.moved, hashes.target);
  assert.notEqual(canonical(moved.fields), canonical(repeat.fields));
  assert.equal(
    moved.fields.runs.findIndex((run) => run.kind === 'anchor'),
    2,
  );
  assert.deepEqual(moved.fields.runs, [
    { kind: 'text', text: 'Left ' },
    { kind: 'text', text: ' Right ' },
    { kind: 'anchor', widget: 'chip' },
  ]);
  assert.equal(moved.fields.direction, repeat.fields.direction);
  assert.deepEqual(
    moved.fields.runs.filter((run) => run.kind === 'text'),
    repeat.fields.runs.filter((run) => run.kind === 'text'),
  );
  assert.deepEqual(moved.falsifier, {
    kind: 'moved-anchor',
    widget: 'chip',
    fromIndex: 1,
    toIndex: 2,
  });

  // Moving does not mutate the original fact, target, or repeat control.
  assert.equal(fact.fields.runs[1].kind, 'anchor');
  assert.equal(target.fields.runs[1].kind, 'anchor');
  assert.equal(repeat.fields.runs[1].kind, 'anchor');
  assert.equal(target.falsifier, undefined);
  assert.equal(repeat.falsifier, undefined);
});

test('moveAnchor rejects a no-op anchor index and supports moving to start', () => {
  const { target } = lowerExtracted(sampleExtraction());
  assert.throws(() => moveAnchor(target, 1), /identical-source-to-itself/);
  const toStart = moveAnchor(target, 'start');
  assert.equal(toStart.fields.runs[0].kind, 'anchor');
  assert.notEqual(sha256Text(canonical(toStart)), sha256Text(canonical(target)));
  assert.equal(toStart.falsifier.toIndex, 0);
  assert.equal(canonical(repeatPlan(target)), canonical(target));
});

test('invalid extractions and non-distinguishable flanking runs are rejected', () => {
  assert.throws(
    () => lowerExtracted({ operation: 'Gtk.Box.vertical', values: sampleExtraction().values }),
    /expected Gtk\.TextView\.anchor/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.TextView.anchor',
      values: {
        direction: 'ltr',
        runs: [
          { kind: 'text', text: 'Same ' },
          { kind: 'anchor', widget: 'chip' },
          { kind: 'text', text: ' Same ' },
        ],
      },
    }),
    /distinguishable/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.TextView.anchor',
      values: {
        direction: 'ltr',
        runs: [
          { kind: 'anchor', widget: 'chip' },
          { kind: 'text', text: 'Left ' },
          { kind: 'text', text: ' Right ' },
        ],
      },
    }),
    /between two text runs/,
  );
  assert.throws(
    () => lowerExtracted({
      operation: 'Gtk.TextView.anchor',
      values: {
        direction: 'ttb',
        runs: sampleExtraction().values.runs,
      },
    }),
    /unsupported inline direction/,
  );
});

test('cross-platform lowering records the GTK text-child-anchor semantic loss', () => {
  const registry = compile();
  const { fact } = lowerExtracted(sampleExtraction(), registry);
  const webPlan = registry.lower(fact, 'web');
  assert.equal(webPlan.operation, 'inline-layout');
  assert.ok(
    webPlan.diagnostics.some(
      (entry) => entry.code === 'check-platform-semantics'
        && entry.platform === 'gtk'
        && entry.detail.includes('GtkTextView'),
    ),
  );
});

test('lowerDirectory lowers all four width-scale cases with distinct moved plans', () => {
  const root = mkdtempSync(join(tmpdir(), 'gtk-flow-inline-lower-'));
  try {
    const extracted = sampleExtraction();
    for (const width of [390, 1440]) {
      for (const scale of [1, 2]) {
        const dir = join(root, `${width}-${scale}`);
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, 'read.json'), `${JSON.stringify(extracted)}\n`);
      }
    }
    const summary = lowerDirectory(root);
    assert.equal(summary.cases.length, 4);
    for (const entry of summary.cases) {
      assert.equal(entry.hashes.repeat, entry.hashes.target);
      assert.notEqual(entry.hashes.moved, entry.hashes.repeat);
      const saved = JSON.parse(
        readFileSync(join(root, `${entry.width}-${entry.scale}`, 'lowered.json'), 'utf8'),
      );
      assert.equal(saved.target.operation, 'text-child-anchor');
      assert.notEqual(canonical(saved.moved), canonical(saved.repeat));
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
