// Frozen inputs for the macOS button-label capture. Do not edit numbers to improve a score.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const sourcePlatform = 'macos-swiftui';
const targetPlatform = 'appkit';
const file = 'experiments/style-wrapper-round2/macos-button-label/plan.mjs';
const registry = compile();

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

function build(id, role, values) {
  const location = { file, fixture: `control.action/${id}` };
  const fact = registry.extract({ platform: sourcePlatform, operation: 'Button', values, location });
  if (fact.meaning !== 'control.action') throw new Error(`${id}: meaning ${fact.meaning}`);
  const plan = registry.lower(fact, targetPlatform);
  if (plan.operation !== 'button') throw new Error(`${id}: lowered ${plan.operation}`);
  if (plan.platformFields && Object.keys(plan.platformFields).length) {
    throw new Error(`${id}: platform fields crossed the boundary`);
  }
  const row = rules.find((item) => item.id === 'control.action');
  if (row.platforms[sourcePlatform].read !== 'Button') throw new Error(`${id}: source read changed`);
  if (row.platforms[targetPlatform].draw !== 'button') throw new Error(`${id}: target draw changed`);
  for (const field of ['label', 'enabled', 'action']) {
    if (JSON.stringify(fact.fields[field]) !== JSON.stringify(values[field])) {
      throw new Error(`${id}: field ${field} changed during extract`);
    }
  }
  const losses = Object.fromEntries(
    plan.diagnostics
      .filter((item) => item.code === 'check-platform-semantics')
      .map((item) => [item.platform, item.detail]),
  );
  if (!losses[sourcePlatform] || !losses[targetPlatform]) throw new Error(`${id}: missing semantic diagnostics`);
  return {
    meaning: 'control.action',
    id,
    role,
    sourceDeclaration: { platform: sourcePlatform, operation: 'Button', values },
    consumed: Object.keys(fact.fields),
    dropped: fact.diagnostics.filter((item) => item.code === 'platform-specific-field').map((item) => item.field),
    plan,
    loss: losses,
    fixed: { origin: { x: 16, y: 16 } },
  };
}

const authored = { label: 'Go', enabled: true, action: 'submit' };
const cases = [
  build('positive', 'positive', authored),
  build('disabled', 'negative', { label: 'Go', enabled: false, action: 'submit' }),
];

const planLabel = build('plan-label', 'plan-only', authored);
planLabel.plan.fields.label = 'Halt';
const planEnabled = build('plan-enabled', 'plan-only', authored);
planEnabled.plan.fields.enabled = false;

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
  registry: 'experiments/platform-style-rules/registry.mjs',
  columns: {
    'macos-swiftui': pinColumn('macos-swiftui'),
    appkit: pinColumn('appkit'),
  },
  sourcePlatform,
  targetPlatform,
  viewports,
  passes: ['a', 'b'],
  background: '#ffffff',
  mismatch: 'max channel absolute difference > 20',
  nonblank: 'any channel < 250',
  ink: {
    nonblankBelow: 250,
    glyphBelow: 140,
    contrastAbove: 30,
    bezelInsetY: 6,
  },
  crop: { x: 0, y: 0, width: 200, height: 80, unit: 'logical points, origin top-left' },
  referenceInput: 'sourceDeclaration.values',
  candidateInput: 'plan.fields',
  fixedInput: 'fixed.origin',
  capture: 'NSView.cacheDisplay of the owned offscreen window content view, flattened onto white. No screen, desktop, or other application is read.',
  cases,
  independence: [planLabel, planEnabled],
  boundaries: [
    { id: 'pressed', appearance: 'aqua', highlighted: true },
    { id: 'system-appearance', appearance: 'inherit', highlighted: false },
    { id: 'cell-draw', appearance: 'aqua', highlighted: false },
  ],
};

const destination = process.argv[2];
if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} cases=${cases.length} independence=${document.independence.length}`);
