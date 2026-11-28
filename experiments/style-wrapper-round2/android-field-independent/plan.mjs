// Authored Compose values are frozen before registry compile().
// View arms read a deep copy that has been through extract() and lower().
// A plan-only patch is applied to that copy and is never written back onto the source.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';

const file = 'experiments/style-wrapper-round2/android-field-independent/plan.mjs';
const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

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

// Frozen before compile(). These objects are the Compose reference inputs.
const table = [
  {
    id: 'flow.block',
    sourceOperation: 'Column',
    varied: 'spacing',
    assertion: 'The gap between the two swatches equals spacing. Sizes and colors stay fixed.',
    source: { children: ['a', 'b'], spacing: 12 },
    sourceNegative: { children: ['a', 'b'], spacing: 0 },
    candidatePatch: { spacing: 28 },
    cause: {
      reference: 'Column reads the authored spacing 12 frozen before registry compile.',
      candidate: 'Only the lowered vertical-layout plan.fields spacing is replaced with 28.',
      sourceNegative: 'The authored Column spacing expression is 0. The View arm keeps the baseline plan.',
    },
  },
  {
    id: 'flow.inline',
    sourceOperation: 'AnnotatedString',
    varied: 'runs',
    assertion: 'Each run is painted in order. The icon token is an inline swatch, not a removed sibling.',
    source: { runs: ['가 A ', 'icon', ' z'], direction: 'ltr' },
    sourceNegative: { runs: ['가 A ', ' z'], direction: 'ltr' },
    candidatePatch: { runs: ['가 A ', 'icon', ' z', 'icon'] },
    cause: {
      reference: 'AnnotatedString reads the authored runs, including one icon token.',
      candidate: 'Only the lowered styled-text plan.fields runs gain a second icon token.',
      sourceNegative: 'The authored runs drop the icon token. The View arm keeps the baseline plan.',
    },
  },
  {
    id: 'layout.axis',
    sourceOperation: 'Row',
    varied: 'spacing',
    assertion: 'Axis and spacing are separate fields. The candidate changes only spacing. The source-negative changes only axis.',
    source: { axis: 'horizontal', children: ['label', 'icon'], spacing: 8 },
    sourceNegative: { axis: 'vertical', children: ['label', 'icon'], spacing: 8 },
    candidatePatch: { spacing: 28 },
    cause: {
      reference: 'Row reads the authored horizontal axis and spacing 8.',
      candidate: 'Only the lowered linear-layout plan.fields spacing is replaced with 28.',
      sourceNegative: 'The authored Row axis expression is vertical. The View arm keeps the horizontal plan.',
    },
  },
  {
    id: 'text.run',
    sourceOperation: 'Text',
    varied: 'text',
    assertion: 'The measure width stays 90. Only the text field changes.',
    source: { text: 'Wrap boundary for glyph ink.', font: { family: 'platform-default', sizeSp: 16 }, language: 'en', direction: 'ltr' },
    sourceNegative: { text: 'Wrap', font: { family: 'platform-default', sizeSp: 16 }, language: 'en', direction: 'ltr' },
    candidatePatch: { text: 'Wrap boundary for glyph ink. Unseen third sentence adds another line of ink.' },
    cause: {
      reference: 'Text reads the authored sentence frozen before registry compile.',
      candidate: 'Only the lowered layout-text plan.fields text is replaced with the longer sentence.',
      sourceNegative: 'The authored text expression is Wrap. The View arm keeps the baseline plan.',
    },
  },
  {
    id: 'image.fit',
    sourceOperation: 'Image',
    varied: 'fit',
    assertion: 'crop, fit, and fill are read from the fit field. The frame stays 48 by 32.',
    source: { asset: 'mark', fit: 'crop', intrinsicSize: { width: 80, height: 40 } },
    sourceNegative: { asset: 'mark', fit: 'fit', intrinsicSize: { width: 80, height: 40 } },
    candidatePatch: { fit: 'fill' },
    cause: {
      reference: 'Image reads the authored fit crop.',
      candidate: 'Only the lowered scale-image plan.fields fit is replaced with fill.',
      sourceNegative: 'The authored Image fit expression is fit. The View arm keeps crop.',
    },
  },
  {
    id: 'control.edit',
    sourceOperation: 'TextField',
    varied: 'value',
    assertion: 'The value field is the text. Hint and enabled stay at the authored values.',
    source: { value: 'Ada', hint: 'Name', enabled: true },
    sourceNegative: { value: '', hint: 'Name', enabled: true },
    candidatePatch: { value: 'Bea' },
    cause: {
      reference: 'TextField reads the authored value Ada.',
      candidate: 'Only the lowered editable-text plan.fields value is replaced with Bea.',
      sourceNegative: 'The authored TextField value expression is empty. The View arm keeps Ada.',
    },
  },
  {
    id: 'control.action',
    sourceOperation: 'Button',
    varied: 'label',
    assertion: 'The candidate changes only the lowered label. The source-negative flips enabled on the Button source operation.',
    source: { label: 'Save', enabled: false, action: 'save' },
    sourceNegative: { label: 'Save', enabled: true, action: 'save' },
    candidatePatch: { label: 'Archive' },
    cause: {
      reference: 'Button reads the authored label Save and enabled false.',
      candidate: 'Only the lowered button plan.fields label is replaced with Archive. enabled stays false.',
      sourceNegative: 'The authored Button enabled expression is true. The View arm keeps the disabled Save plan.',
    },
    referenceControl: {
      operation: 'Button',
      reason: 'enabled is a Button source operation. The candidate mutation is the lowered label, so the enabled control stays on the reference.',
    },
  },
  {
    id: 'scroll.axis',
    sourceOperation: 'verticalScroll',
    varied: 'offset',
    assertion: 'The scroll offset is the only change. Content height and stripe sizes stay fixed.',
    source: { axis: 'vertical', offset: 24, content: { height: 90 } },
    sourceNegative: { axis: 'vertical', offset: 0, content: { height: 90 } },
    candidatePatch: { offset: 41 },
    cause: {
      reference: 'verticalScroll reads the authored offset 24.',
      candidate: 'Only the lowered scroll-container plan.fields offset is replaced with 41.',
      sourceNegative: 'The authored offset expression is 0. The View arm keeps offset 24.',
    },
  },
  {
    id: 'style.winner',
    sourceOperation: 'Modifier.chain',
    varied: 'declarations',
    assertion: 'Declaration order is a Modifier.chain source operation. The candidate removes the background from the lowered plan instead of swapping order.',
    source: { declarations: ['background', 'padding'], scope: 'element' },
    sourceNegative: { declarations: ['padding', 'background'], scope: 'element' },
    candidatePatch: { declarations: ['padding'] },
    cause: {
      reference: 'Modifier.chain reads authored order background then padding.',
      candidate: 'Only the lowered resolve-attributes plan.fields declarations keep padding. The reference still has both declarations.',
      sourceNegative: 'The authored modifier order is padding then background. That order stays on the reference and is not copied onto the View plan.',
    },
    referenceControl: {
      operation: 'Modifier.chain',
      reason: 'View setBackground and setPadding do not encode declaration order. The order swap is the reference source operation. The plan-only edit removes the background so the candidate pixels can move.',
    },
  },
  {
    id: 'style.default',
    sourceOperation: 'CompositionLocal',
    varied: 'policy',
    assertion: 'Policy decides who sees the inherited value and who sees the toolkit default.',
    source: { property: 'ink', policy: 'provided-or-default', inheritedValue: '#921c36' },
    sourceNegative: { property: 'ink', policy: 'provided', inheritedValue: '#921c36' },
    candidatePatch: { policy: 'default' },
    cause: {
      reference: 'CompositionLocal reads the authored policy provided-or-default.',
      candidate: 'Only the lowered resolve-theme plan.fields policy is replaced with default.',
      sourceNegative: 'The authored policy expression is provided. The View arm keeps provided-or-default.',
    },
  },
  {
    id: 'length.resolve',
    sourceOperation: 'Dp',
    varied: 'value',
    assertion: 'Child width is the percent value of the named parent measure. The witness swatch stays 48.',
    source: { value: 50, unit: 'percent', reference: 'parent-width-200' },
    sourceNegative: { value: 10, unit: 'percent', reference: 'parent-width-200' },
    candidatePatch: { value: 80 },
    cause: {
      reference: 'Dp reads the authored value 50 percent.',
      candidate: 'Only the lowered resolve-dimension plan.fields value is replaced with 80.',
      sourceNegative: 'The authored value expression is 10. The View arm keeps 50.',
    },
  },
  {
    id: 'paint.order',
    sourceOperation: 'Modifier.zIndex',
    varied: 'depth',
    assertion: 'Overlap follows the numeric depth map. The candidate raises only the outer sibling.',
    source: { children: ['group', 'outer'], depth: { group: 2, inner: 1, outer: 1 } },
    sourceNegative: { children: ['group', 'outer'], depth: { group: 0, inner: 1, outer: 1 } },
    candidatePatch: { depth: { group: 2, inner: 1, outer: 6 } },
    cause: {
      reference: 'Modifier.zIndex reads the authored depth map with group 2.',
      candidate: 'Only the lowered order-by-z plan.fields depth raises outer to 6.',
      sourceNegative: 'The authored group depth expression is 0. The View arm keeps group 2.',
    },
  },
];

function freeze(value) {
  if (value && typeof value === 'object' && !Object.isFrozen(value)) {
    for (const item of Object.values(value)) freeze(item);
    Object.freeze(value);
  }
  return value;
}

function copy(value) {
  if (Array.isArray(value)) return value.map(copy);
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, copy(item)]));
  }
  return value;
}

freeze(table);
freeze(visuals);
const snapshot = JSON.stringify(table);

function sha256(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function differ(left, right) {
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  return [...keys].filter((key) => JSON.stringify(left[key]) !== JSON.stringify(right[key]));
}

function sharesNested(left, right) {
  if (!left || !right || typeof left !== 'object' || typeof right !== 'object') return false;
  for (const key of Object.keys(left)) {
    const item = left[key];
    if (item && typeof item === 'object' && item === right[key]) return true;
  }
  return false;
}

const painters = ['Adapter.kt', 'ComposeReplay.kt', 'Measure.kt', 'PlanFields.kt'];
const painterSha = {};
for (const name of painters) {
  const local = new URL(`./src/test/java/sh/dui/fieldreplay/${name}`, import.meta.url);
  const prior = new URL(`../android-field-replay/src/test/java/sh/dui/fieldreplay/${name}`, import.meta.url);
  const localSha = sha256(local);
  let priorSha = null;
  try {
    priorSha = sha256(prior);
  } catch {
    priorSha = null;
  }
  if (priorSha && priorSha !== localSha) throw new Error(`${name} drifted from android-field-replay`);
  painterSha[name] = { sha256: localSha, priorSha256: priorSha, matchesFieldReplay: priorSha === localSha };
}

export function buildPlan() {
  if (JSON.stringify(table) !== snapshot) throw new Error('authored table changed before compile');
  const registry = compile();
  if (JSON.stringify(table) !== snapshot) throw new Error('registry compile mutated the authored table');
  const rows = table.map((row, index) => {
    const location = { file, line: 140 + index, id: row.id };
    const fact = registry.extract({
      platform: 'compose',
      operation: row.sourceOperation,
      values: copy(row.source),
      location,
    });
    if (fact.meaning !== row.id) throw new Error(`${row.id}: ${JSON.stringify(fact.diagnostics || fact)}`);
    const lowered = registry.lower(fact, 'view');
    if (!lowered.operation || !lowered.fields) throw new Error(`${row.id}: ${JSON.stringify(lowered.diagnostics || lowered)}`);
    if (sharesNested(row.source, lowered.fields)) throw new Error(`${row.id}: plan.fields aliases authored values`);
    const nativeFields = copy(lowered.fields);
    const candidateFields = copy(lowered.fields);
    for (const [key, value] of Object.entries(row.candidatePatch)) candidateFields[key] = copy(value);
    const candidateDiff = differ(nativeFields, candidateFields);
    const negativeDiff = differ(row.source, row.sourceNegative);
    if (candidateDiff.length !== 1 || candidateDiff[0] !== row.varied) {
      throw new Error(`${row.id} candidate changed ${candidateDiff.join(',')}`);
    }
    if (negativeDiff.length !== 1) throw new Error(`${row.id} source-negative changed ${negativeDiff.join(',')}`);
    if (JSON.stringify(candidateFields) === JSON.stringify(row.source)) {
      throw new Error(`${row.id} candidate plan.fields repeats the authored source`);
    }
    if (JSON.stringify(candidateFields) === JSON.stringify(row.sourceNegative)) {
      throw new Error(`${row.id} candidate plan.fields repeats the source-negative`);
    }
    if (JSON.stringify(nativeFields) === JSON.stringify(candidateFields)) {
      throw new Error(`${row.id} candidate did not move the lowered plan`);
    }
    return {
      id: row.id,
      varied: row.varied,
      sourceOperation: row.sourceOperation,
      viewOperation: lowered.operation,
      assertion: row.assertion,
      cause: row.cause,
      referenceControl: row.referenceControl ?? null,
      sourceNegativeField: negativeDiff[0],
      source: copy(row.source),
      sourceNegative: copy(row.sourceNegative),
      nativePlan: { operation: lowered.operation, fields: nativeFields },
      candidatePlan: { operation: lowered.operation, fields: candidateFields },
      inputs: {
        reference: 'source',
        native: 'nativePlan.fields',
        candidateReference: 'source',
        candidate: 'candidatePlan.fields',
        sourceNegativeReference: 'sourceNegative',
        sourceNegativeNative: 'nativePlan.fields',
        samePlanFieldsPassedToBoth: false,
      },
    };
  });
  if (JSON.stringify(table) !== snapshot) throw new Error('lower() mutated the authored table');
  const ids = rows.map((row) => row.id);
  if (ids.includes('layout.grid')) throw new Error('layout.grid is not in this plan');
  for (const id of ['layout.overlay', 'list.items', 'navigation.destination']) {
    if (ids.includes(id)) throw new Error(`${id} is not in this plan`);
  }
  if (new Set(ids).size !== 12) throw new Error(`expected 12 rows, got ${ids.length}`);
  const winner = rows.find((row) => row.id === 'style.winner');
  if (!winner || winner.referenceControl?.operation !== 'Modifier.chain') throw new Error('style.winner lost its source operation');
  if (JSON.stringify(winner.sourceNegative.declarations) !== JSON.stringify(['padding', 'background'])) {
    throw new Error('style.winner source-negative is not the order swap');
  }
  if (JSON.stringify(winner.candidatePlan.fields.declarations) !== JSON.stringify(['padding'])) {
    throw new Error('style.winner candidate is not the background removal');
  }
  for (const row of rows) {
    if (row.sourceOperation === row.viewOperation) throw new Error(`${row.id} collapsed source and view operations`);
    if (!visuals[row.viewOperation]) throw new Error(`${row.id} missing visuals for ${row.viewOperation}`);
  }
  return {
    registry: 'experiments/platform-style-rules/registry.mjs',
    authoredBeforeCompile: true,
    viewports,
    wholeFrame: {
      mismatch: 'A pixel differs when the maximum absolute RGB channel delta is greater than 0 for identity and greater than 20 for a moved arm.',
      pixels390: 390 * 844,
      pixels1440: 1440 * 920,
    },
    omitted: {
      'layout.grid': 'Not included. The pinned Compose BOM 2024.10.01 has no non-lazy foundation Grid. LazyVerticalGrid is a different operation and is not drawn. Include this row only when androidx.compose.foundation.layout.GridKt loads. A separate task addresses it otherwise.',
    },
    painters: painterSha,
    visuals,
    rows,
  };
}

if (process.argv[1] && process.argv[1].endsWith('plan.mjs')) {
  const destination = process.argv[2];
  if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
  const document = buildPlan();
  writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
  console.log(`wrote ${destination} rows=${document.rows.length}`);
}
