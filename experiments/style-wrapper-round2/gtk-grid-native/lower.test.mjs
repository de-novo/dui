import assert from 'node:assert/strict';
import test from 'node:test';
import { canonical, changeSpan, lowerNative, withholdCss } from './lower.mjs';

const native = {
  columnWidths: [40, 60],
  rowHeight: 18,
  background: '#e7e1d6',
  columnSpacing: 0,
  rowSpacing: 0,
  children: [
    { id: 'span', column: 0, row: 0, width: 2, height: 1, color: '#921c36' },
    { id: 'b', column: 0, row: 1, width: 1, height: 1, color: '#16745c' },
    { id: 'c', column: 1, row: 1, width: 1, height: 1, color: '#1d4e89' },
  ],
};

test('a web CSS grid declaration does not lower to gtk', () => {
  const { fact, plan } = withholdCss();
  assert.equal(fact.meaning, 'layout.grid');
  assert.deepEqual(fact.source.cssDeclarationFields, ['tracks', 'spans']);
  assert.equal(plan.operation, undefined);
  assert.deepEqual(plan.diagnostics.map((entry) => entry.field).sort(), ['spans', 'tracks']);
  assert.ok(plan.diagnostics.every((entry) => entry.code === 'unconverted-css-declaration' && entry.target === 'gtk'));
});

test('native GtkGrid placement lowers to a distinct grid-attach fixture', () => {
  const { fact, target, changed } = lowerNative(native);
  assert.equal(fact.meaning, 'layout.grid');
  assert.equal(fact.source.platform, 'gtk');
  assert.equal(fact.source.operation, 'Gtk.Grid.attach');
  assert.deepEqual(fact.fields.tracks, [40, 60]);
  assert.deepEqual(fact.fields.items, ['span', 'b', 'c']);
  assert.equal(fact.fields.spans.span, 2);
  assert.equal(fact.fields.placement, undefined);
  assert.ok(fact.diagnostics.some((entry) => entry.code === 'platform-specific-field' && entry.field === 'placement'));
  assert.equal(target.operation, 'grid-attach');
  assert.equal(target.meaning, undefined);
  assert.deepEqual(target.fields, fact.fields);
  assert.equal(target.platformFields.placement[0].width, 2);
  assert.equal(target.platformFields.rowHeight, 18);
  assert.equal(target.diagnostics.some((entry) => entry.code === 'check-platform-semantics'), false);
  assert.notEqual(canonical(fact), canonical(target));
  assert.equal(changed.fields.spans.span, 1);
  assert.equal(changed.platformFields.placement[0].width, 1);
  assert.equal(changed.platformFields.placement[1].column, 0);
  assert.equal(fact.fields.spans.span, 2);
  assert.equal(target.fields.spans.span, 2);
  assert.notEqual(canonical(target), canonical(changed));
});

test('repeating the same span is rejected', () => {
  const { target } = lowerNative(native);
  assert.throws(() => changeSpan(target, 'span', 2), /identical-source-to-itself/);
  const changed = changeSpan(target, 'span', 1);
  assert.equal(canonical(target).includes('"span":2'), true);
  assert.equal(changed.change.kind, 'span-and-attach-width');
});
