// Frozen inputs for the hosted-window follow-up. Do not edit numbers to improve a score.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const sourcePlatform = 'macos-swiftui';
const targetPlatform = 'appkit';
const file = 'experiments/style-wrapper-round2/macos-hosted/plan.mjs';
const registry = compile();

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];
const navy = '#1f4e79';
const rust = '#c4492c';
const green = '#2f6f4e';
const paper = '#e7e1d6';
const background = '#ffffff';

function rect(x, y, width, height) {
  return { x, y, width, height };
}

function build(meaning, id, role, operation, values, fixed, expect) {
  const location = { file, fixture: `${meaning}/${id}` };
  const fact = registry.extract({ platform: sourcePlatform, operation, values, location });
  if (fact.meaning !== meaning) throw new Error(`${meaning}/${id}: meaning ${fact.meaning}`);
  const plan = registry.lower(fact, targetPlatform);
  if (!plan.operation) throw new Error(`${meaning}/${id}: no draw operation`);
  for (const field of Object.keys(values)) {
    const neutral = fact.fields && Object.hasOwn(fact.fields, field);
    if (neutral && JSON.stringify(fact.fields[field]) !== JSON.stringify(values[field])) {
      throw new Error(`${meaning}/${id}: field ${field} changed`);
    }
    if (!neutral && !fact.diagnostics.some((item) => item.code === 'platform-specific-field' && item.field === field)) {
      throw new Error(`${meaning}/${id}: residual ${field} was not diagnosed`);
    }
  }
  if (plan.platformFields && Object.keys(plan.platformFields).length) {
    throw new Error(`${meaning}/${id}: platform fields crossed the boundary`);
  }
  const losses = Object.fromEntries(plan.diagnostics.filter((item) => item.code === 'check-platform-semantics').map((item) => [item.platform, item.detail]));
  if (!losses[sourcePlatform] || !losses[targetPlatform]) {
    throw new Error(`${meaning}/${id}: missing semantic diagnostics`);
  }
  const row = rules.find((item) => item.id === meaning);
  const sourceCell = row.platforms[sourcePlatform];
  const targetCell = row.platforms[targetPlatform];
  if (sourceCell.read !== operation) throw new Error(`${meaning}/${id}: ${operation} is not the live read`);
  if (plan.operation !== targetCell.draw) throw new Error(`${meaning}/${id}: lowered ${plan.operation} is not the live draw`);
  return {
    meaning,
    id,
    role,
    sourceDeclaration: { platform: sourcePlatform, operation, values },
    consumed: Object.keys(fact.fields),
    dropped: fact.diagnostics.filter((item) => item.code === 'platform-specific-field').map((item) => item.field),
    plan,
    loss: losses,
    fixed,
    expect,
  };
}

const editFrame = rect(16, 16, 160, 28);
const editFixed = { frame: editFrame, fontSize: 13, typed: '!' };
const actionFrame = rect(16, 16, 88, 28);
const actionSwatch = rect(120, 16, 36, 28);
const actionFixed = { frame: actionFrame, swatch: actionSwatch, fired: rust, idle: paper };
const listFrame = rect(16, 16, 160, 110);
const listFixed = {
  frame: listFrame,
  rowHeight: 22,
  insert: { key: 'k0', title: 'Zero', color: green },
};
const scrollFrame = rect(16, 16, 80, 36);
const scrollBands = [
  { y: 0, height: 36, color: navy },
  { y: 36, height: 36, color: rust },
  { y: 72, height: 48, color: green },
];
const scrollFixed = { frame: scrollFrame, bands: scrollBands };
const scrollContent = { width: 80, height: 120 };
const navSplit = { x: 16, y: 16, sidebar: 120, detail: 180, height: 150 };
const navFixed = {
  split: navSplit,
  destinations: {
    detail: { title: 'Detail', color: navy },
    other: { title: 'Other', color: green },
  },
  swatch: { width: 100, height: 40 },
};

const cases = [
  build('control.edit', 'positive', 'positive', 'TextField', {
    value: 'Ada', hint: 'Name', enabled: true, frame: editFrame,
  }, editFixed, {
    pixels: 'behavior',
    value: 'Ada!',
    enabled: true,
    focused: true,
  }),
  build('control.edit', 'disabled', 'negative', 'TextField', {
    value: 'Ada', hint: 'Name', enabled: false, frame: editFrame,
  }, editFixed, {
    pixels: 'behavior',
    value: 'Ada',
    enabled: false,
    focused: false,
    changedField: 'enabled',
  }),
  build('control.action', 'positive', 'positive', 'Button', {
    label: 'Go', enabled: true, action: 'submit', frame: actionFrame,
  }, actionFixed, {
    pixels: 'behavior',
    clicks: 1,
    enabled: true,
  }),
  build('control.action', 'disabled', 'negative', 'Button', {
    label: 'Go', enabled: false, action: 'submit', frame: actionFrame,
  }, actionFixed, {
    pixels: 'behavior',
    clicks: 0,
    enabled: false,
    changedField: 'enabled',
  }),
  build('list.items', 'positive', 'positive', 'List', {
    items: [{ key: 'k1', title: 'One', color: navy }, { key: 'k2', title: 'Two', color: rust }],
    keys: ['k1', 'k2'],
    frame: listFrame,
  }, listFixed, {
    pixels: 'behavior',
    keysAfterInsert: ['k0', 'k1', 'k2'],
  }),
  build('list.items', 'reversed-keys', 'negative', 'List', {
    items: [{ key: 'k2', title: 'Two', color: rust }, { key: 'k1', title: 'One', color: navy }],
    keys: ['k2', 'k1'],
    frame: listFrame,
  }, listFixed, {
    pixels: 'behavior',
    keysAfterInsert: ['k0', 'k2', 'k1'],
    changedField: 'keys',
  }),
  build('scroll.axis', 'positive', 'positive', 'ScrollView', {
    axis: 'vertical', offset: { x: 0, y: 36 }, content: scrollContent, frame: scrollFrame,
  }, scrollFixed, {
    pixels: 'geometry',
    offsetY: 36,
    viewport: rust,
    outside: background,
  }),
  build('scroll.axis', 'zero-offset', 'negative', 'ScrollView', {
    axis: 'vertical', offset: { x: 0, y: 0 }, content: scrollContent, frame: scrollFrame,
  }, scrollFixed, {
    pixels: 'geometry',
    offsetY: 0,
    viewport: navy,
    outside: background,
    changedField: 'offset',
  }),
  build('navigation.destination', 'detail', 'positive', 'NavigationSplitView', {
    destination: 'detail', arguments: { id: '7' },
  }, navFixed, {
    pixels: 'behavior',
    destination: 'detail',
    argument: '7',
    color: navy,
  }),
  build('navigation.destination', 'other', 'negative', 'NavigationSplitView', {
    destination: 'other', arguments: { id: '7' },
  }, navFixed, {
    pixels: 'behavior',
    destination: 'other',
    argument: '7',
    color: green,
    changedField: 'destination',
  }),
];

const independence = build('control.edit', 'candidate-value', 'candidate-only', 'TextField', {
  value: 'Ada', hint: 'Name', enabled: true, frame: editFrame,
}, editFixed, { pixels: 'independence', value: 'Ada!' });
independence.plan.fields.value = 'Zed';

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

const crops = {
  'control.edit': rect(0, 0, 220, 80),
  'control.action': rect(0, 0, 200, 80),
  'list.items': rect(0, 0, 200, 150),
  'scroll.axis': rect(0, 0, 130, 80),
  'navigation.destination': rect(0, 0, 340, 200),
};

const document = {
  registry: 'experiments/platform-style-rules/registry.mjs',
  columns: {
    'macos-swiftui': pinColumn('macos-swiftui'),
    appkit: pinColumn('appkit'),
  },
  sourcePlatform,
  targetPlatform,
  viewports,
  passes: ['a', 'b'],
  background,
  mismatch: 'max channel absolute difference > 20',
  nonblank: 'any channel < 250',
  crops,
  referenceInput: 'sourceDeclaration.values',
  candidateInput: 'plan.fields',
  fixedInput: 'fixed',
  capture: 'NSView.cacheDisplay of the owned window content view, plus a blank-region composite of that view\'s own subviews. No screen, desktop, or other application is read.',
  cases,
  independence,
};

const destination = process.argv[2];
if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} cases=${cases.length}`);
