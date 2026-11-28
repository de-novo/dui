// Frozen before capture. Do not edit fixture numbers to improve a measured score.
// SwiftUI Text.concatenated extracts runs and direction. Lowering to UIKit
// keeps those fields and drops fontSize, origin, and width. The probe copies
// that dropped paint from the authored declaration. A plan-only mutation
// reverses runs after lower and leaves the source fact alone.
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const sourcePlatform = 'swiftui';
const targetPlatform = 'uikit';
const file = 'experiments/style-wrapper-round2/ios-inline/plan.mjs';
const meaning = 'flow.inline';
const registry = compile();
const row = rules.find((item) => item.id === meaning);
const sourceCell = row.platforms[sourcePlatform];
const targetCell = row.platforms[targetPlatform];
if (sourceCell.read !== 'Text.concatenated') throw new Error(`source read ${sourceCell.read}`);
if (targetCell.draw !== 'attributed-text') throw new Error(`target draw ${targetCell.draw}`);

const wine = '#921c36';
const navy = '#123a73';
const green = '#1f7a4d';
const paint = { fontSize: 28, origin: { x: 8, y: 8 } };

function build(id, role, runs, direction, width, line) {
  const values = {
    runs,
    direction,
    fontSize: paint.fontSize,
    origin: { x: paint.origin.x, y: paint.origin.y },
    width,
  };
  const location = { file, line, fixture: `${meaning}/${id}` };
  const fact = registry.extract({
    platform: sourcePlatform,
    operation: sourceCell.read,
    values,
    location,
  });
  if (fact.meaning !== meaning) throw new Error(`${id}: meaning ${fact.meaning}`);
  const plan = registry.lower(fact, targetPlatform);
  if (plan.operation !== targetCell.draw) throw new Error(`${id}: draw ${plan.operation}`);
  for (const field of ['runs', 'direction']) {
    if (JSON.stringify(fact.fields[field]) !== JSON.stringify(values[field])) {
      throw new Error(`${id}: extract changed ${field}`);
    }
    if (JSON.stringify(plan.fields[field]) !== JSON.stringify(values[field])) {
      throw new Error(`${id}: lower changed ${field}`);
    }
  }
  for (const field of ['fontSize', 'origin', 'width']) {
    if (Object.hasOwn(plan.fields, field)) throw new Error(`${id}: ${field} survived lowering`);
    if (!fact.diagnostics.some((item) => item.code === 'platform-specific-field' && item.field === field)) {
      throw new Error(`${id}: ${field} was not diagnosed`);
    }
  }
  if (Object.keys(plan.platformFields).length !== 0) throw new Error(`${id}: platform fields leaked`);
  const losses = Object.fromEntries(
    plan.diagnostics
      .filter((item) => item.code === 'check-platform-semantics')
      .map((item) => [item.platform, item.detail]),
  );
  if (losses[sourcePlatform] !== sourceCell.loss || losses[targetPlatform] !== targetCell.loss) {
    throw new Error(`${id}: losses ${JSON.stringify(losses)}`);
  }
  const fixed = { fontSize: paint.fontSize, origin: { x: paint.origin.x, y: paint.origin.y }, width };
  return {
    id,
    meaning,
    role,
    sourceDeclaration: { platform: sourcePlatform, operation: sourceCell.read, values },
    consumed: Object.keys(fact.fields),
    dropped: ['fontSize', 'origin', 'width'],
    fact,
    plan,
    fixed,
    column: {
      source: { read: sourceCell.read, draw: sourceCell.draw, loss: sourceCell.loss },
      target: { read: targetCell.read, draw: targetCell.draw, loss: targetCell.loss },
    },
    trace: [
      { step: 'compile', registry: 'experiments/platform-style-rules/registry.mjs', table: 'experiments/platform-style-rules/table.mjs' },
      { step: 'extract', platform: sourcePlatform, operation: sourceCell.read, kept: ['runs', 'direction'], dropped: ['fontSize', 'origin', 'width'] },
      { step: 'lower', target: targetPlatform, operation: plan.operation, losses },
    ],
    repeat: ['a', 'b'],
  };
}

function planOnly(base) {
  const item = structuredClone(base);
  item.id = 'plan-only-runs';
  item.role = 'plan-only';
  const sourceRuns = structuredClone(item.sourceDeclaration.values.runs);
  const factRuns = structuredClone(item.fact.fields.runs);
  if (JSON.stringify(sourceRuns) !== JSON.stringify(factRuns)) throw new Error('source and fact runs diverged before mutation');
  item.plan.fields.runs = [...item.plan.fields.runs].reverse();
  if (JSON.stringify(item.sourceDeclaration.values.runs) !== JSON.stringify(sourceRuns)) throw new Error('source runs moved');
  if (JSON.stringify(item.fact.fields.runs) !== JSON.stringify(factRuns)) throw new Error('fact runs moved');
  if (JSON.stringify(item.plan.fields.runs) === JSON.stringify(sourceRuns)) throw new Error('plan runs did not change');
  if (JSON.stringify(item.fixed) !== JSON.stringify(base.fixed)) throw new Error('paint context moved');
  if (item.plan.fields.direction !== item.sourceDeclaration.values.direction) throw new Error('direction moved');
  item.planOnly = {
    heldSource: true,
    sibling: base.id,
    reversedSibling: 'order-reversed',
    field: 'runs',
    mutation: 'reverse run order after lower',
    sourceRuns,
    planRuns: item.plan.fields.runs,
  };
  item.trace = [
    ...item.trace,
    {
      step: 'plan-only-mutation',
      field: 'runs',
      isolates: 'sourceDeclaration.values and fact.fields',
      referenceInput: 'sourceDeclaration.values',
      candidateInput: 'plan.fields',
      paintContext: 'fixed copy of authored fontSize, origin, and width',
    },
  ];
  return item;
}

const orderRuns = [
  { text: '가', color: wine, weight: 'bold' },
  { text: 'W', color: navy, weight: 'regular' },
];
const bidiRuns = [
  { text: 'Hello ', color: navy, weight: 'regular' },
  { text: 'שלום ', color: wine, weight: 'bold' },
  { text: '한글', color: green, weight: 'regular' },
];
const wrapRuns = [
  { text: '가나다 ', color: wine, weight: 'bold' },
  { text: 'Hello ', color: navy, weight: 'regular' },
  { text: 'שלום ', color: wine, weight: 'bold' },
  { text: '라마', color: green, weight: 'regular' },
];

const cases = [
  build('order-ltr', 'order', orderRuns, 'ltr', 140, 48),
  build('order-reversed', 'order', [...orderRuns].reverse(), 'ltr', 140, 49),
  build('weight-color', 'weight-color', [
    { text: '가', color: navy, weight: 'regular' },
    { text: 'W', color: wine, weight: 'bold' },
  ], 'ltr', 140, 50),
  build('bidi-ltr', 'bidi', bidiRuns, 'ltr', 320, 51),
  build('bidi-rtl', 'bidi', bidiRuns, 'rtl', 320, 52),
  build('wrap', 'wrap', wrapRuns, 'ltr', 120, 53),
];
cases.push(planOnly(cases[0]));

const document = {
  viewports: [
    { width: 390, height: 844 },
    { width: 1440, height: 920 },
  ],
  region: { x: 0, y: 0, width: 360, height: 300 },
  plate: { x: 0, y: 0, width: 360, height: 180 },
  scale: 1,
  background: '#ffffff',
  mismatch: 'a pixel counts above 20 when the max absolute RGB channel difference is greater than 20',
  nonblank: 'any channel below 250',
  referenceInput: 'sourceDeclaration.values',
  candidateInput: 'plan.fields plus the fixed paint context for fontSize, origin, and width',
  construction: {
    swiftui: 'Text.+ with per-run font weight and foregroundStyle',
    uikit: 'one UILabel.attributedText from one NSAttributedString',
    rejectedSurrogate: 'HStack and UIStackView',
  },
  colors: { wine, navy, green },
  scaleControl: {
    id: 'order-ltr',
    scale: 2,
    viewport: { width: 390, height: 844 },
    expect: { pixel: { width: 780, height: 1688 } },
    note: 'Scale 2 is a separate bitmap. It is not compared with the scale-1 buffer.',
  },
  cases,
};

const out = process.argv[2];
if (out) writeFileSync(out, `${JSON.stringify(document, null, 2)}\n`);
else process.stdout.write(`${JSON.stringify(document, null, 2)}\n`);
