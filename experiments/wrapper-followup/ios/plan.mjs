// Frozen before any capture. Positions, sizes and colors are the web overlay
// fixture (parent margin 28,18 and 160×90 #e7e1d6; child 24,16 and 36×20 #921c36).
// The negative case is that child offset with the sign flipped. Do not edit
// these values to improve a measured score.
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];
const scale = 1;
const alignment = 'topLeading';
const parentPaint = { x: 28, y: 18, width: 160, height: 90, color: '#e7e1d6' };
const cases = [
  {
    id: 'positive',
    line: 16,
    child: { x: 24, y: 16, width: 36, height: 20, color: '#921c36' },
  },
  {
    id: 'negative-origin',
    line: 21,
    child: { x: -24, y: -16, width: 36, height: 20, color: '#921c36' },
  },
];

const registry = compile();

function parentLocalVisual(parent, child) {
  return {
    parent: { x: parent.x, y: parent.y, width: parent.width, height: parent.height },
    child: {
      x: parent.x + child.x,
      y: parent.y + child.y,
      width: child.width,
      height: child.height,
    },
  };
}

const built = cases.map((item) => {
  const location = { file: 'experiments/wrapper-followup/ios/plan.mjs', line: item.line };
  const authored = { alignment, parent: parentPaint, child: item.child };
  const fact = registry.extract({
    platform: 'swiftui',
    operation: 'ZStack',
    location,
    values: {
      children: ['parent', 'child'],
      alignment,
      offsets: {
        parent: { x: parentPaint.x, y: parentPaint.y },
        child: { x: item.child.x, y: item.child.y },
      },
      width: { parent: parentPaint.width, child: item.child.width },
      height: { parent: parentPaint.height, child: item.child.height },
      color: { parent: parentPaint.color, child: item.child.color },
    },
  });
  const plan = registry.lower(fact, 'uikit');
  return {
    id: item.id,
    authored,
    parentLocalVisual: parentLocalVisual(parentPaint, item.child),
    fact,
    plan,
  };
});

for (const item of built) {
  if (item.fact.meaning !== 'layout.overlay') throw new Error(`${item.id}: meaning ${item.fact.meaning}`);
  if (item.plan.operation !== 'layered-views') throw new Error(`${item.id}: operation ${item.plan.operation}`);
  const offsets = item.plan.fields.offsets;
  if (offsets.parent.x !== 28 || offsets.parent.y !== 18) throw new Error(`${item.id}: parent offset changed`);
  if (offsets.child.x !== item.authored.child.x || offsets.child.y !== item.authored.child.y) {
    throw new Error(`${item.id}: child offset was not preserved`);
  }
  if (item.plan.fields.alignment !== 'topLeading') throw new Error(`${item.id}: alignment changed`);
  for (const key of ['width', 'height', 'color']) {
    if (key in item.plan.fields) throw new Error(`${item.id}: ${key} survived lowering`);
  }
  const details = item.plan.diagnostics.map((item) => `${item.platform || ''}:${item.detail || item.field || item.code}`);
  if (!details.includes('swiftui:size-proposal') || !details.includes('uikit:constraints')) {
    throw new Error(`${item.id}: missing semantic diagnostics ${details.join(',')}`);
  }
}

const document = {
  registry: 'experiments/platform-style-rules/registry.mjs',
  meaning: 'layout.overlay',
  source: { platform: 'swiftui', operation: 'ZStack' },
  target: { platform: 'uikit', operation: 'layered-views' },
  viewports,
  scale,
  background: '#ffffff',
  mismatch: 'max channel absolute difference > 20',
  nonblank: 'any channel < 250',
  region: { x: 0, y: 0, width: 360, height: 300 },
  cases: built,
};

const destination = process.argv[2];
if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} cases=${built.map((item) => item.id).join(',')}`);
