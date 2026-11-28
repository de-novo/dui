// Build the field-replay plan from the registry. Each arm changes one plan field.
// Fixture geometry and colors live here, not in the draw adapter.
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';

const file = 'experiments/style-wrapper-round2/android-field-replay/plan.mjs';
const registry = compile();
const excluded = ['layout.overlay', 'list.items', 'navigation.destination'];

const visuals = {
  'vertical-layout': {
    origin: { x: 8, y: 8 },
    nodes: {
      a: { kind: 'swatch', width: 80, height: 20, color: '#921c36' },
      b: { kind: 'swatch', width: 60, height: 20, color: '#16745c' },
    },
  },
  'styled-text': {
    origin: { x: 8, y: 8 },
    width: 220,
    textSizeSp: 16,
    color: '#1a1a1a',
    inlineToken: 'icon',
    inline: { width: 12, height: 12, color: '#921c36' },
  },
  'linear-layout': {
    origin: { x: 8, y: 8 },
    row: { width: 160 },
    nodes: {
      label: {
        kind: 'text',
        text: 'Flexible label under pressure wraps',
        sizeSp: 14,
        color: '#1a1a1a',
        width: 100,
        height: 40,
      },
      icon: { kind: 'swatch', width: 24, height: 24, color: '#921c36' },
    },
  },
  'grid-layout': {
    origin: { x: 8, y: 8 },
    cell: { width: 54, height: 18 },
    frame: { width: 108, height: 72 },
    colors: { span: '#921c36', b: '#16745c', c: '#1d4e89' },
  },
  'layout-text': {
    origin: { x: 8, y: 8 },
    measureWidth: 90,
    color: '#1a1a1a',
  },
  'scale-image': {
    origin: { x: 8, y: 8 },
    frame: { width: 48, height: 32 },
    mark: {
      width: 80,
      height: 40,
      bars: [
        { x: 0, y: 0, width: 8, height: 40, color: '#ff0000' },
        { x: 30, y: 8, width: 12, height: 12, color: '#00aa00' },
        { x: 70, y: 0, width: 10, height: 10, color: '#0000ff' },
      ],
    },
  },
  'editable-text': {
    origin: { x: 8, y: 8 },
    frame: { width: 200, height: 80 },
    sizeSp: 16,
  },
  button: {
    origin: { x: 8, y: 8 },
    frame: { width: 72, height: 32 },
  },
  'scroll-container': {
    outerOrigin: { x: 8, y: 8 },
    outer: { width: 70, height: 30 },
    port: { x: 8, y: 0, width: 80, height: 36 },
    head: { width: 80, height: 30, color: '#921c36' },
    tail: { width: 80, height: 60, color: '#16745c' },
  },
  'resolve-attributes': {
    origin: { x: 8, y: 8 },
    frame: { width: 60, height: 44 },
    padding: 18,
    background: '#921c36',
  },
  'resolve-theme': {
    origin: { x: 8, y: 8 },
    swatch: { width: 20, height: 16 },
    siblingY: 28,
    composeDefault: '#111111',
    attribute: 'android:colorBackground',
  },
  'resolve-dimension': {
    origin: { x: 8, y: 8 },
    measures: {
      'parent-width-200': { width: 200, height: 16 },
    },
    child: { height: 16, color: '#921c36' },
    witness: { x: 8, y: 32, width: 48, height: 16, color: '#16745c' },
  },
  'order-by-z': {
    stage: { x: 8, y: 8, width: 140, height: 90 },
    group: { x: 8, y: 8, width: 70, height: 60 },
    inner: { width: 50, height: 40, color: '#16745c' },
    outer: { x: 36, y: 28, width: 50, height: 40, color: '#921c36' },
  },
};

const rows = [
  {
    id: 'flow.block',
    varied: 'spacing',
    sourceOperation: 'Column',
    assertion: 'The gap between the two swatches equals spacing. Sizes and colors stay fixed.',
    arms: [
      ['authored', { children: ['a', 'b'], spacing: 12 }],
      ['twin', { children: ['a', 'b'], spacing: 0 }],
      ['unseen', { children: ['a', 'b'], spacing: 28 }],
    ],
  },
  {
    id: 'flow.inline',
    varied: 'runs',
    sourceOperation: 'AnnotatedString',
    assertion: 'Each run is painted in order. The icon token is an inline swatch, not a removed sibling.',
    arms: [
      ['authored', { runs: ['가 A ', 'icon', ' z'], direction: 'ltr' }],
      ['twin', { runs: ['가 A ', ' z'], direction: 'ltr' }],
      ['unseen', { runs: ['가 A ', 'icon', ' z', 'icon'], direction: 'ltr' }],
    ],
  },
  {
    id: 'layout.axis',
    varied: 'axis',
    sourceOperation: 'Row',
    assertion: 'Axis and spacing are separate fields. The third arm changes only spacing.',
    arms: [
      ['authored', { axis: 'horizontal', children: ['label', 'icon'], spacing: 8 }],
      ['twin', { axis: 'vertical', children: ['label', 'icon'], spacing: 8 }],
      ['unseen', { axis: 'horizontal', children: ['label', 'icon'], spacing: 28 }],
    ],
  },
  {
    id: 'layout.grid',
    varied: 'spans',
    sourceOperation: 'Grid',
    assertion: 'Each item span is read from the spans map. Tracks stay 2.',
    arms: [
      ['authored', { tracks: 2, items: ['span', 'b', 'c'], spans: { span: 2 } }],
      ['twin', { tracks: 2, items: ['span', 'b', 'c'], spans: { span: 1 } }],
      ['unseen', { tracks: 2, items: ['span', 'b', 'c'], spans: { c: 2 } }],
    ],
  },
  {
    id: 'text.run',
    varied: 'text',
    sourceOperation: 'Text',
    assertion: 'The measure width stays 90. Only the text field changes, so wrap height follows the string.',
    arms: [
      ['authored', { text: 'Wrap boundary for glyph ink.', font: { family: 'platform-default', sizeSp: 16 }, language: 'en', direction: 'ltr' }],
      ['twin', { text: 'Wrap', font: { family: 'platform-default', sizeSp: 16 }, language: 'en', direction: 'ltr' }],
      ['unseen', { text: 'Wrap boundary for glyph ink. Unseen third sentence adds another line of ink.', font: { family: 'platform-default', sizeSp: 16 }, language: 'en', direction: 'ltr' }],
    ],
  },
  {
    id: 'image.fit',
    varied: 'fit',
    sourceOperation: 'Image',
    assertion: 'crop, fit, and the unseen fill mode are read from the fit field. The frame stays 48 by 32.',
    arms: [
      ['authored', { asset: 'mark', fit: 'crop', intrinsicSize: { width: 80, height: 40 } }],
      ['twin', { asset: 'mark', fit: 'fit', intrinsicSize: { width: 80, height: 40 } }],
      ['unseen', { asset: 'mark', fit: 'fill', intrinsicSize: { width: 80, height: 40 } }],
    ],
  },
  {
    id: 'control.edit',
    varied: 'value',
    sourceOperation: 'TextField',
    assertion: 'The value field is the text. Hint and enabled stay at the authored values.',
    arms: [
      ['authored', { value: 'Ada', hint: 'Name', enabled: true }],
      ['twin', { value: '', hint: 'Name', enabled: true }],
      ['unseen', { value: 'Bea', hint: 'Name', enabled: true }],
    ],
  },
  {
    id: 'control.action',
    varied: 'enabled',
    sourceOperation: 'Button',
    assertion: 'Enabled is tested with touch and the accessibility enabled bit. The third arm changes only the label.',
    arms: [
      ['authored', { label: 'Save', enabled: false, action: 'save' }],
      ['twin', { label: 'Save', enabled: true, action: 'save' }],
      ['unseen', { label: 'Archive', enabled: false, action: 'save' }],
    ],
  },
  {
    id: 'scroll.axis',
    varied: 'offset',
    sourceOperation: 'verticalScroll',
    assertion: 'The scroll offset is the only change. Content height and stripe sizes stay fixed.',
    arms: [
      ['authored', { axis: 'vertical', offset: 24, content: { height: 90 } }],
      ['twin', { axis: 'vertical', offset: 0, content: { height: 90 } }],
      ['unseen', { axis: 'vertical', offset: 41, content: { height: 90 } }],
    ],
  },
  {
    id: 'style.winner',
    varied: 'declarations',
    sourceOperation: 'Modifier.chain',
    assertion: 'Declaration order is applied as written on Compose. View attribute order is a separate question.',
    arms: [
      ['authored', { declarations: ['background', 'padding'], scope: 'element' }],
      ['twin', { declarations: ['padding', 'background'], scope: 'element' }],
      ['unseen', { declarations: ['padding'], scope: 'element' }],
    ],
  },
  {
    id: 'style.default',
    varied: 'policy',
    sourceOperation: 'CompositionLocal',
    assertion: 'Policy decides who sees the inherited value and who sees the toolkit default.',
    arms: [
      ['authored', { property: 'ink', policy: 'provided-or-default', inheritedValue: '#921c36' }],
      ['twin', { property: 'ink', policy: 'provided', inheritedValue: '#921c36' }],
      ['unseen', { property: 'ink', policy: 'default', inheritedValue: '#921c36' }],
    ],
  },
  {
    id: 'length.resolve',
    varied: 'value',
    sourceOperation: 'Dp',
    assertion: 'Child width is the percent value of the named parent measure. The witness swatch stays 48.',
    arms: [
      ['authored', { value: 50, unit: 'percent', reference: 'parent-width-200' }],
      ['twin', { value: 10, unit: 'percent', reference: 'parent-width-200' }],
      ['unseen', { value: 80, unit: 'percent', reference: 'parent-width-200' }],
    ],
  },
  {
    id: 'paint.order',
    varied: 'depth',
    sourceOperation: 'Modifier.zIndex',
    assertion: 'Overlap follows the numeric depth map. The third arm raises only the outer sibling.',
    arms: [
      ['authored', { children: ['group', 'outer'], depth: { group: 2, inner: 1, outer: 1 } }],
      ['twin', { children: ['group', 'outer'], depth: { group: 0, inner: 1, outer: 1 } }],
      ['unseen', { children: ['group', 'outer'], depth: { group: 2, inner: 1, outer: 6 } }],
    ],
  },
];

function differ(left, right) {
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  return [...keys].filter((key) => JSON.stringify(left[key]) !== JSON.stringify(right[key]));
}

export function buildPlan() {
  if (rows.length !== 13) throw new Error(`expected 13 rows, got ${rows.length}`);
  const built = rows.map((row, index) => {
    if (excluded.includes(row.id)) throw new Error(`excluded row included: ${row.id}`);
    const location = { file, line: 107 + index, id: row.id };
    const arms = row.arms.map(([name, values]) => {
      const fact = registry.extract({ platform: 'compose', operation: row.sourceOperation, values, location });
      if (fact.meaning !== row.id) throw new Error(`${row.id} ${name}: ${fact.meaning || JSON.stringify(fact.diagnostics)}`);
      const plan = registry.lower(fact, 'view');
      if (!plan.operation) throw new Error(`${row.id} ${name}: no view operation`);
      return { name, unseen: name === 'unseen', values, fact, plan };
    });
    const [authored, twin, unseen] = arms;
    const twinDiff = differ(authored.plan.fields, twin.plan.fields);
    const unseenDiff = differ(authored.plan.fields, unseen.plan.fields);
    if (twinDiff.length !== 1) throw new Error(`${row.id} twin changed ${twinDiff.join(',')}`);
    if (unseenDiff.length !== 1) throw new Error(`${row.id} unseen changed ${unseenDiff.join(',')}`);
    if (JSON.stringify(twin.plan.fields) === JSON.stringify(unseen.plan.fields)) {
      throw new Error(`${row.id} unseen repeats the twin`);
    }
    return {
      id: row.id,
      varied: row.varied,
      sourceOperation: row.sourceOperation,
      viewOperation: authored.plan.operation,
      assertion: row.assertion,
      twinField: twinDiff[0],
      unseenField: unseenDiff[0],
      arms,
    };
  });
  const ids = new Set(built.map((row) => row.id));
  for (const id of excluded) {
    if (ids.has(id)) throw new Error(`excluded ${id} was emitted`);
  }
  return {
    registry: 'experiments/platform-style-rules/registry.mjs',
    pinned: {
      gradle: '8.12',
      agp: '8.7.3',
      kotlin: '2.0.21',
      composeBom: '2024.10.01',
      robolectric: '4.16.1',
      compileSdk: 34,
      sdk: 33,
      material3: 'androidx.compose.material3:material3 from the BOM',
    },
    viewports: [
      { width: 390, height: 844 },
      { width: 1440, height: 920 },
    ],
    excluded,
    visuals,
    rows: built,
  };
}

if (process.argv[1] && process.argv[1].endsWith('plan.mjs')) {
  const destination = process.argv[2];
  if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
  const document = buildPlan();
  writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
  console.log(`wrote ${destination} rows=${document.rows.length}`);
}
