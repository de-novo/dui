// One registry lowering per platform-mapping-rules id. Paint that lowering drops
// stays in authored. The Android replay reads plan.operation.
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';

const registry = compile();
const file = 'experiments/style-wrapper-round2/android/rows-plan.mjs';
const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

const specs = [
  ['flow.block', 'Column', { children: ['a', 'b'], spacing: 12 }, 'second top equals first bottom plus spacing 12', 'spacing 0'],
  ['flow.inline', 'AnnotatedString', { runs: ['가 A ', 'icon', ' z'], direction: 'ltr' }, '12px mark sits between the two runs', 'mark removed'],
  ['layout.axis', 'Row', { axis: 'horizontal', children: ['label', 'icon'], spacing: 8 }, 'fixed icon is on the label row, not below it', 'vertical axis'],
  ['layout.grid', 'Grid', { tracks: 2, items: ['span', 'b', 'c'], spans: { span: 2 } }, 'span track is wider than one cell', 'span is one cell'],
  ['layout.overlay', 'Box', { children: ['parent', 'child'], alignment: 'topStart', offsets: { parent: { x: 28, y: 18 }, child: { x: 24, y: 16 } }, childClip: 'visible' }, 'child origin is parent origin plus (24,16)', 'child offset (0,0)'],
  ['text.run', 'Text', { text: 'Wrap boundary for glyph ink.', font: { family: 'platform-default', sizeSp: 16 }, language: 'en', direction: 'ltr' }, 'width 90 wraps taller than width 420', 'width 420 single line'],
  ['image.fit', 'Image', { asset: 'mark', fit: 'crop', intrinsicSize: { width: 80, height: 40 } }, 'crop hides the source left edge that fit shows', 'fit'],
  ['control.edit', 'TextField', { value: 'Ada', hint: 'Name', enabled: true }, 'value is Ada and the empty twin is blank', 'value empty'],
  ['control.action', 'Button', { label: 'Save', enabled: false, action: 'save' }, 'disabled control does not fire and stays within the 72-wide parent', 'enabled click fires'],
  ['list.items', 'LazyColumn', { items: ['Alpha', 'Beta', 'Gamma', 'Delta'], keys: ['a', 'b', 'c', 'd'] }, 'key a is placed and key d is outside a 30px viewport', 'no items'],
  ['scroll.axis', 'verticalScroll', { axis: 'vertical', offset: 24, content: { height: 90 } }, 'offset 24 shows the lower stripe; the ancestor clip hides the overflow', 'offset 0'],
  ['navigation.destination', 'NavController.navigate', { destination: 'archive', arguments: { from: 'inbox' } }, 'back stack visits archive and returns to inbox', 'no navigate call'],
  ['style.winner', 'Modifier.chain', { declarations: ['background', 'padding'], scope: 'element' }, 'background-then-padding paints the outer edge; the reverse does not', 'padding then background'],
  ['style.default', 'CompositionLocal', { property: 'ink', policy: 'provided-or-default', inheritedValue: '#921c36' }, 'provided ink differs from the default sibling', 'sibling also provided'],
  ['length.resolve', 'Dp', { value: 50, unit: 'percent', reference: 'parent-width-200' }, 'child width is half of the 200 parent at the observed density', 'child width fixed at 10px'],
  ['paint.order', 'Modifier.zIndex', { children: ['group', 'outer'], depth: { group: 2, inner: 1, outer: 1 } }, 'parent scope paints the group above the later sibling', 'group depth 0'],
];

const rows = specs.map(([id, operation, values, assertion, negative], index) => {
  const location = { file, line: 14 + index, id };
  const fact = registry.extract({ platform: 'compose', operation, values, location });
  if (fact.meaning !== id) throw new Error(`${id}: meaning ${fact.meaning || fact.diagnostics?.[0]?.code}`);
  const plan = registry.lower(fact, 'view');
  if (!plan.operation) throw new Error(`${id}: no view operation`);
  return {
    id,
    declaration: `${operation} ${JSON.stringify(values)}`,
    assertion,
    negative,
    fact,
    plan,
  };
});

if (rows.length !== 16) throw new Error(`expected 16 rows, got ${rows.length}`);

const document = {
  registry: 'experiments/platform-style-rules/registry.mjs',
  viewports,
  background: '#ffffff',
  rows,
};
const destination = process.argv[2];
if (!destination) throw new Error('Usage: node rows-plan.mjs OUT.json');
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} rows=${rows.length}`);
