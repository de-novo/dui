// Frozen geometry matches the prior overlay pilot. Clip policy is derived from
// the Compose modifier list, then carried on layout.overlay as childClip.
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';
import { explainChildClip } from './clip-policy.mjs';

const registry = compile();
const file = 'experiments/style-wrapper-round2/android/plan.mjs';

function layer(role, line, source, rect) {
  const explained = explainChildClip(source);
  const childClip = explained.childClip;
  const location = { file, line, role };
  const fact = registry.extract({
    platform: 'compose',
    operation: 'Box',
    location,
    values: {
      children: [role],
      alignment: 'topStart',
      offsets: { x: rect.x, y: rect.y },
      childClip,
      width: rect.width,
      height: rect.height,
      color: rect.color,
    },
  });
  const plan = registry.lower(fact, 'view');
  if (fact.meaning !== 'layout.overlay') throw new Error(`${role}: ${fact.meaning}`);
  if (plan.operation !== 'layered-views') throw new Error(`${role}: ${plan.operation}`);
  if (plan.fields.childClip !== childClip) throw new Error(`${role}: childClip dropped`);
  if ('color' in plan.fields || 'width' in plan.fields) throw new Error(`${role}: paint survived lowering`);
  return {
    role,
    owned: true,
    source,
    childClip,
    signedOperation: explained.signedOperation,
    diagnostic: explained.diagnostic,
    rect,
    fact,
    plan,
  };
}

const parent = { x: 28, y: 18, width: 160, height: 90, color: '#e7e1d6' };
const childSize = { width: 36, height: 20, color: '#921c36' };
const ordinary = { container: 'Box', modifiers: ['offset', 'size', 'background'] };
const bounds = { container: 'Box', modifiers: ['offset', 'size', 'clipToBounds', 'background'] };
const opaque = { container: 'Box', modifiers: ['graphicsLayer(clip=true)'], opaque: true };

const cases = [
  {
    id: 'positive',
    note: 'Signed box-offset-size-background. Child inside the parent. No clip modifier.',
    layers: [layer('parent', 36, ordinary, parent)],
    child: { x: 24, y: 16, ...childSize },
    pixels: true,
  },
  {
    id: 'negative-origin',
    note: 'Same signed box-offset-size-background as positive. Child offset is that pair with the sign flipped.',
    layers: [layer('parent', 43, ordinary, parent)],
    child: { x: -24, y: -16, ...childSize },
    pixels: true,
  },
  {
    id: 'nested-mixed',
    note: 'Ancestor is signed box-offset-size-clipToBounds-background. Inner is signed box-offset-size-background. The lists are derived separately. The child overflows both.',
    layers: [
      layer('ancestor', 50, bounds, { x: 10, y: 10, width: 180, height: 110, color: '#c4b8a4' }),
      layer('inner', 51, ordinary, { x: 20, y: 16, width: 100, height: 60, color: '#e7e1d6' }),
    ],
    child: { x: -24, y: -16, ...childSize },
    pixels: true,
  },
  {
    id: 'opaque-unresolved',
    note: 'Opaque graphicsLayer clip. No pixel candidate.',
    layers: [layer('parent', 58, opaque, parent)],
    child: { x: -24, y: -16, ...childSize },
    pixels: false,
  },
];

for (const item of cases) {
  const policies = item.layers.map((entry) => entry.childClip);
  if (item.id === 'opaque-unresolved' && policies.some((value) => value !== 'unresolved')) {
    throw new Error('opaque case resolved a clip');
  }
  if (item.id !== 'opaque-unresolved' && policies.includes('unresolved')) {
    throw new Error(`${item.id}: unexpected unresolved clip`);
  }
  if (item.id === 'positive' || item.id === 'negative-origin') {
    if (item.layers[0].signedOperation !== 'box-offset-size-background') {
      throw new Error(`${item.id}: measured parent is not the signed plain Box`);
    }
  }
  if (item.id === 'nested-mixed') {
    if (item.layers[0].signedOperation !== 'box-offset-size-clipToBounds-background') {
      throw new Error('ancestor is not the signed clipToBounds Box');
    }
    if (item.layers[1].signedOperation !== 'box-offset-size-background') {
      throw new Error('inner Box lost its own visible operation');
    }
    if (item.layers[0].childClip !== 'bounds' || item.layers[1].childClip !== 'visible') {
      throw new Error('nested parents do not keep independent clips');
    }
  }
}

const document = {
  registry: 'experiments/platform-style-rules/registry.mjs',
  meaning: 'layout.overlay',
  policy: 'explainChildClip classifies one Box from its own modifier list. A proved paint body or background does not clip. An unproved name such as decorate is unresolved. clipToBounds beside a geometry modifier is unresolved unless the list is the signed operation box-offset-size-clipToBounds-background or sole clipToBounds. Ownership replay sets clipChildren on each owned FrameLayout from that value and does not clear another parent.',
  modes: ['default', 'blanket', 'ownership'],
  viewports: [
    { width: 390, height: 844 },
    { width: 1440, height: 920 },
  ],
  background: '#ffffff',
  child: 'authored paint, not a registry field',
  cases,
};

const destination = process.argv[2];
if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} cases=${cases.map((item) => item.id).join(',')}`);
