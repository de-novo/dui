// Live table only. SwiftUI reads sourceDeclaration. AppKit reads plan.fields.
// A multiplier is an authored parent.widthAnchor expression. A "%" unit is not rewritten as one.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const sourcePlatform = 'macos-swiftui';
const targetPlatform = 'appkit';
const file = 'experiments/style-wrapper-round2/macos-context/plan.mjs';
const registry = compile();
const sourceText = readFileSync(new URL(import.meta.url), 'utf8').split('\n');

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];
const navy = '#1f4e79';
const mark = '#921c36';
const rust = '#c4492c';
const green = '#2f6f4e';
const paper = '#e7e1d6';
const ink = '#111111';
const wrongInk = '#5b2a86';

function locate(fixture) {
  const needle = `fixture('${fixture}')`;
  const index = sourceText.findIndex((line) => line.includes(needle));
  if (index < 0) throw new Error(`Missing fixture marker ${fixture}`);
  return { file, line: index + 1, fixture };
}

function build(meaning, id, role, operation, values, fixed) {
  const location = locate(id);
  const fact = registry.extract({ platform: sourcePlatform, operation, values, location });
  if (fact.meaning !== meaning) throw new Error(`${id}: meaning ${fact.meaning}`);
  const plan = registry.lower(fact, targetPlatform);
  if (!plan.operation) throw new Error(`${id}: no draw operation`);
  for (const field of Object.keys(values)) {
    const neutral = fact.fields && Object.hasOwn(fact.fields, field);
    if (neutral && JSON.stringify(fact.fields[field]) !== JSON.stringify(values[field])) {
      throw new Error(`${id}: field ${field} changed during extract`);
    }
    if (!neutral && !fact.diagnostics.some((item) => item.code === 'platform-specific-field' && item.field === field)) {
      throw new Error(`${id}: residual ${field} was not diagnosed`);
    }
  }
  if (plan.platformFields && Object.keys(plan.platformFields).length) {
    throw new Error(`${id}: platform fields crossed the boundary`);
  }
  const losses = Object.fromEntries(
    plan.diagnostics.filter((item) => item.code === 'check-platform-semantics').map((item) => [item.platform, item.detail]),
  );
  if (!losses[sourcePlatform] || !losses[targetPlatform]) {
    throw new Error(`${id}: missing semantic diagnostics`);
  }
  const row = rules.find((item) => item.id === meaning);
  const sourceCell = row.platforms[sourcePlatform];
  const targetCell = row.platforms[targetPlatform];
  if (sourceCell.read !== operation) throw new Error(`${id}: ${operation} is not the live read ${sourceCell.read}`);
  if (plan.operation !== targetCell.draw) throw new Error(`${id}: lowered ${plan.operation} is not the live draw ${targetCell.draw}`);
  return {
    meaning,
    id,
    role,
    sourceDeclaration: { platform: sourcePlatform, operation, values, location },
    consumed: Object.keys(fact.fields).sort(),
    dropped: fact.diagnostics.filter((item) => item.code === 'platform-specific-field').map((item) => item.field).sort(),
    fact,
    plan,
    column: {
      source: { read: sourceCell.read, draw: sourceCell.draw, loss: sourceCell.loss },
      target: { read: targetCell.read, draw: targetCell.draw, loss: targetCell.loss },
    },
    fixed,
  };
}

function same(left, right, label) {
  if (JSON.stringify(left) !== JSON.stringify(right)) throw new Error(label);
}

function planOnly(base, id, mutation) {
  const copy = structuredClone(base);
  copy.id = id;
  copy.role = 'plan-only';
  copy.heldSource = base.id;
  for (const [key, value] of Object.entries(mutation)) {
    if (JSON.stringify(copy.plan.fields[key]) === JSON.stringify(value)) {
      throw new Error(`${id}: ${key} did not change`);
    }
    copy.plan.fields[key] = value;
  }
  same(copy.sourceDeclaration, base.sourceDeclaration, `${id}: sourceDeclaration moved`);
  same(copy.fixed, base.fixed, `${id}: fixed geometry moved`);
  if (JSON.stringify(copy.plan.fields) === JSON.stringify(base.plan.fields)) {
    throw new Error(`${id}: plan.fields stayed the same`);
  }
  return copy;
}

const styleFixed = {
  origin: { x: 16, y: 16 },
  swatch: { width: 36, height: 20 },
  gap: 8,
  initialInk: ink,
  explicitSibling: rust,
  nestedOverride: green,
};

function styleValues(policy, inheritedValue) {
  return {
    property: 'color',
    policy,
    inheritedValue,
    ...styleFixed,
  };
}

const inheritNavy = build('style.default', 'inherit-navy', 'inherit', 'EnvironmentValues', styleValues('inherit', navy), styleFixed);
fixture('inherit-navy');
const inheritMark = build('style.default', 'inherit-mark', 'parent-change', 'EnvironmentValues', styleValues('inherit', mark), styleFixed);
fixture('inherit-mark');
const initial = build('style.default', 'initial', 'initial', 'EnvironmentValues', styleValues('initial', navy), styleFixed);
fixture('initial');
const stylePlan = planOnly(inheritNavy, 'plan-only', { inheritedValue: wrongInk });

const child = { height: 16, color: navy };

function lengthFixed(parentWidth) {
  return {
    parent: { x: 16, y: 16, width: parentWidth, height: 40, color: paper },
    child,
  };
}

function lengthValues(value, unit, reference, parentWidth) {
  return { value, unit, reference, ...lengthFixed(parentWidth) };
}

const multiplierW200 = build(
  'length.resolve', 'multiplier-w200', 'parent-relative', 'View.frame',
  lengthValues(0.5, 'multiplier', 'parent.widthAnchor', 200),
  lengthFixed(200),
);
fixture('multiplier-w200');
const multiplierW280 = build(
  'length.resolve', 'multiplier-w280', 'parent-change', 'View.frame',
  lengthValues(0.5, 'multiplier', 'parent.widthAnchor', 280),
  lengthFixed(280),
);
fixture('multiplier-w280');
const pointsW200 = build(
  'length.resolve', 'points-w200', 'constant', 'View.frame',
  lengthValues(50, 'pt', 'constant', 200),
  lengthFixed(200),
);
fixture('points-w200');
const pointsW280 = build(
  'length.resolve', 'points-w280', 'constant-parent-change', 'View.frame',
  lengthValues(50, 'pt', 'constant', 280),
  lengthFixed(280),
);
fixture('points-w280');
const unresolved = build(
  'length.resolve', 'unresolved-percent', 'unresolved', 'View.frame',
  lengthValues(50, '%', 'parent-content-width', 200),
  lengthFixed(200),
);
fixture('unresolved-percent');
unresolved.unresolved = {
  code: 'unresolved-length',
  field: 'unit',
  unit: '%',
  detail: 'This unit is not an authored parent.widthAnchor multiplier and is not a pt constant. It was not converted to a multiplier and the child was not drawn.',
  location: unresolved.fact.source.location,
};
unresolved.plan.diagnostics.push(unresolved.unresolved);
if (unresolved.unresolved.location !== unresolved.fact.source.location) {
  throw new Error('unresolved diagnostic lost its source location');
}
if (!sourceText[unresolved.unresolved.location.line - 1].includes("fixture('unresolved-percent')")) {
  throw new Error('unresolved location does not point at its fixture marker');
}
if (unresolved.plan.fields.unit !== '%' || unresolved.plan.fields.value !== 50) {
  throw new Error('percent input was rewritten in plan.fields');
}

const lengthPlan = planOnly(multiplierW200, 'plan-only', { unit: 'pt', value: 50 });

const cases = [
  inheritNavy, inheritMark, initial, stylePlan,
  multiplierW200, multiplierW280, pointsW200, pointsW280, unresolved, lengthPlan,
];

function fixture(id) {
  if (!sourceText.some((line) => line.includes(`fixture('${id}')`))) throw new Error(`fixture ${id} is not marked`);
}

for (const item of cases) {
  if (item.meaning === 'style.default') {
    same(Object.keys(item.plan.fields).sort(), ['inheritedValue', 'policy', 'property'], `${item.id}: plan keys`);
    for (const field of ['explicitSibling', 'nestedOverride', 'initialInk', 'origin', 'swatch', 'gap']) {
      if (Object.hasOwn(item.plan.fields, field)) throw new Error(`${item.id}: ${field} entered plan.fields`);
      if (!Object.hasOwn(item.sourceDeclaration.values, field)) throw new Error(`${item.id}: source lost ${field}`);
    }
    same(item.sourceDeclaration.values.explicitSibling, item.fixed.explicitSibling, `${item.id}: sibling split`);
    same(item.sourceDeclaration.values.nestedOverride, item.fixed.nestedOverride, `${item.id}: nested split`);
  }
  if (item.meaning === 'length.resolve') {
    same(Object.keys(item.plan.fields).sort(), ['reference', 'unit', 'value'], `${item.id}: plan keys`);
    if (Object.hasOwn(item.plan.fields, 'parent') || Object.hasOwn(item.plan.fields, 'child')) {
      throw new Error(`${item.id}: geometry entered plan.fields`);
    }
    same(item.sourceDeclaration.values.parent, item.fixed.parent, `${item.id}: parent geometry split`);
    same(item.sourceDeclaration.values.child, item.fixed.child, `${item.id}: child geometry split`);
  }
}

same(stylePlan.sourceDeclaration.values.inheritedValue, navy, 'style plan-only source');
same(stylePlan.plan.fields.inheritedValue, wrongInk, 'style plan-only plan');
same(stylePlan.plan.fields.policy, 'inherit', 'style plan-only policy');
same(lengthPlan.sourceDeclaration.values.unit, 'multiplier', 'length plan-only source unit');
same(lengthPlan.sourceDeclaration.values.value, 0.5, 'length plan-only source value');
same(lengthPlan.plan.fields.unit, 'pt', 'length plan-only plan unit');
same(lengthPlan.plan.fields.value, 50, 'length plan-only plan value');
same(lengthPlan.plan.fields.reference, 'parent.widthAnchor', 'length plan-only keeps the unused reference');
same(multiplierW200.fixed.parent.width, 200, 'parent 200');
same(multiplierW280.fixed.parent.width, 280, 'parent 280');
same(pointsW200.sourceDeclaration.values.value, pointsW280.sourceDeclaration.values.value, 'pt value');
if (multiplierW200.fixed.parent.width === multiplierW280.fixed.parent.width) throw new Error('parent width did not vary');

const meanings = [...new Set(cases.map((item) => item.meaning))];
same(meanings, ['style.default', 'length.resolve'], 'scope');

function pinColumn(platform) {
  const path = new URL(`../../platform-style-rules/platforms/${platform}.json`, import.meta.url);
  const bytes = readFileSync(path);
  const json = JSON.parse(bytes.toString('utf8'));
  if (json.id !== platform) throw new Error(`Column id ${json.id}`);
  return {
    path: `experiments/platform-style-rules/platforms/${platform}.json`,
    sha256: createHash('sha256').update(bytes).digest('hex'),
    id: json.id,
  };
}

const document = {
  scope: {
    directory: 'experiments/style-wrapper-round2/macos-context',
    meanings,
    cases: cases.length,
    viewports: viewports.length,
    passes: ['a', 'b'],
    engines: ['swiftui', 'appkit'],
    pngs: cases.length * viewports.length * 2 * 2,
    registry: 'read-only',
    adjacentExperiments: 'not modified',
  },
  registry: 'experiments/platform-style-rules/registry.mjs',
  columns: {
    'macos-swiftui': pinColumn('macos-swiftui'),
    appkit: pinColumn('appkit'),
  },
  sourcePlatform,
  targetPlatform,
  viewports,
  scale: 1,
  region: { x: 0, y: 0, width: 360, height: 300 },
  background: '#ffffff',
  mismatch: 'max channel absolute difference > 20',
  nonblank: 'any channel < 250',
  referenceInput: 'sourceDeclaration',
  candidateInput: 'plan.fields',
  lengthRule: 'widthAnchor multiplier only when unit is multiplier and reference is parent.widthAnchor. pt uses equalToConstant. % is unresolved at its source location and is not a multiplier.',
  cases,
};

const output = process.argv[2];
if (!output) throw new Error('Usage: plan.mjs OUT.json');
writeFileSync(output, `${JSON.stringify(document, null, 2)}\n`);
process.stdout.write(`cases=${cases.length} meanings=${meanings.join(',')} pngs=${document.scope.pngs}\n`);
