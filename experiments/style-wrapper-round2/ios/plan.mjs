// Frozen before capture. Do not edit values to improve a measured score.
// Each case extracts a SwiftUI source fact through the registry and lowers it
// to UIKit. The probe's SwiftUI arm reads `authored`. The UIKit arm reads
// `plan.operation` and `plan.fields`. Paint that the registry drops stays in
// `authored` and is listed under fixedInputs.
import { deflateSync, crc32 } from 'node:zlib';
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];
const file = 'experiments/style-wrapper-round2/ios/plan.mjs';
const registry = compile();

const navy = '#123a73';
const orange = '#c4521a';
const green = '#1f7a4d';
const wine = '#921c36';
const paper = '#e7e1d6';
const black = '#000000';

function png(width, height, pixel) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y += 1) {
    const row = y * (width * 4 + 1);
    raw[row] = 0;
    for (let x = 0; x < width; x += 1) {
      const [r, g, b, a] = pixel(x, y);
      const index = row + 1 + x * 4;
      raw[index] = r;
      raw[index + 1] = g;
      raw[index + 2] = b;
      raw[index + 3] = a;
    }
  }
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const length = Buffer.alloc(4);
    length.writeUInt32BE(data.length);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body) >>> 0);
    return Buffer.concat([length, body, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  return Buffer.concat([
    signature,
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]).toString('base64');
}

const mark = png(80, 40, (x) => (x < 10 ? [196, 82, 26, 255] : [18, 58, 115, 255]));

function lower(line, operation, values) {
  const fact = registry.extract({
    platform: 'swiftui',
    operation,
    location: { file, line },
    values: { ...values, platformOnly: 'probe' },
  });
  const plan = registry.lower(fact, 'uikit');
  return { fact, plan };
}

function expectPreserved(item, values, draw, meaning) {
  if (item.fact.meaning !== meaning) throw new Error(`${item.id}: meaning ${item.fact.meaning}`);
  if (item.plan.operation !== draw) throw new Error(`${item.id}: operation ${item.plan.operation}`);
  for (const [key, value] of Object.entries(values)) {
    if (JSON.stringify(item.plan.fields[key]) !== JSON.stringify(value)) {
      throw new Error(`${item.id}: field ${key} was not preserved`);
    }
  }
  if ('platformOnly' in item.plan.fields) throw new Error(`${item.id}: platformOnly survived`);
  if (Object.keys(item.plan.platformFields).length !== 0) throw new Error(`${item.id}: platform fields leaked`);
  const details = item.plan.diagnostics.map((entry) => entry.detail || entry.field || entry.code);
  if (!details.includes('probe') && !item.plan.diagnostics.some((entry) => entry.field === 'platformOnly')) {
    throw new Error(`${item.id}: missing platform-specific diagnostic`);
  }
}

function sample(x, y, hex, tolerance = 0) {
  const value = Number.parseInt(hex.slice(1), 16);
  return {
    type: 'sample',
    x,
    y,
    rgb: [(value >> 16) & 255, (value >> 8) & 255, value & 255],
    tolerance,
  };
}

const white = { type: 'sample', x: 0, y: 0, rgb: [255, 255, 255], tolerance: 0 };

const cases = [];

function add(entry, values, draw) {
  const lowered = lower(entry.line, entry.source, values);
  const item = { ...entry, ...lowered };
  delete item.line;
  delete item.source;
  expectPreserved(item, values, draw, entry.meaning);
  cases.push(item);
}

function addPlanOnly(entry, values, draw, mutation) {
  const lowered = lower(entry.line, entry.source, values);
  const item = { ...entry, ...lowered };
  delete item.line;
  delete item.source;
  expectPreserved(item, values, draw, entry.meaning);
  for (const [key, value] of Object.entries(values)) {
    if (JSON.stringify(item.fact.fields[key]) !== JSON.stringify(value)) {
      throw new Error(`${item.id}: source fact ${key} moved`);
    }
  }
  for (const [key, value] of Object.entries(mutation)) {
    if (JSON.stringify(item.plan.fields[key]) === JSON.stringify(value)) {
      throw new Error(`${item.id}: plan-only mutation did not change ${key}`);
    }
    item.plan.fields[key] = value;
  }
  item.planOnly = { heldSource: true, mutation };
  cases.push(item);
}

function splitSample(x, y, swiftHex, kitHex) {
  return {
    type: 'sample',
    x,
    y,
    tolerance: 0,
    arms: {
      swiftui: { rgb: sample(0, 0, swiftHex).rgb },
      uikit: { rgb: sample(0, 0, kitHex).rgb },
    },
  };
}

function splitSemantic(field, swiftEquals, kitEquals) {
  return {
    type: 'semantic',
    field,
    arms: {
      swiftui: { equals: swiftEquals },
      uikit: { equals: kitEquals },
    },
  };
}

add({
  id: 'flow-block-spacing',
  line: 118,
  meaning: 'flow.block',
  twin: 'positive',
  source: 'VStack',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The second block starts one spacing below the first.',
  authored: {
    children: ['alpha', 'beta'],
    spacing: 14,
    boxes: {
      alpha: { width: 90, height: 22, color: navy },
      beta: { width: 70, height: 22, color: orange },
    },
    origin: { x: 16, y: 16 },
  },
  checks: [whiteSample(40, 44), sample(40, 60, orange)],
}, { children: ['alpha', 'beta'], spacing: 14 }, 'vertical-stack');

add({
  id: 'flow-block-touch',
  line: 136,
  meaning: 'flow.block',
  twin: 'negative',
  source: 'VStack',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Spacing zero makes the second block touch the first.',
  authored: {
    children: ['alpha', 'beta'],
    spacing: 0,
    boxes: {
      alpha: { width: 90, height: 22, color: navy },
      beta: { width: 70, height: 22, color: orange },
    },
    origin: { x: 16, y: 16 },
  },
  checks: [sample(40, 44, orange)],
}, { children: ['alpha', 'beta'], spacing: 0 }, 'vertical-stack');

add({
  id: 'flow-inline-ltr',
  line: 154,
  meaning: 'flow.inline',
  twin: 'positive',
  source: 'Text.concatenated',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Left-to-right places the pair at the leading edge.',
  authored: {
    runs: [
      { text: '가', color: wine, weight: 'bold' },
      { text: 'W', color: navy, weight: 'regular' },
    ],
    direction: 'ltr',
    box: { x: 8, y: 8, width: 140, height: 40 },
    fontSize: 28,
  },
  checks: [{ type: 'ink-min-x', max: 30 }, { type: 'ink-color', hex: wine, min: 20 }, { type: 'ink-color', hex: navy, min: 20 }],
}, {
  runs: [{ text: '가', style: 'emphasis' }, { text: 'W', style: 'plain' }],
  direction: 'ltr',
}, 'attributed-text');

add({
  id: 'flow-inline-rtl',
  line: 176,
  meaning: 'flow.inline',
  twin: 'negative',
  source: 'Text.concatenated',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Right-to-left places the same pair at the trailing edge.',
  authored: {
    runs: [
      { text: '가', color: wine, weight: 'bold' },
      { text: 'W', color: navy, weight: 'regular' },
    ],
    direction: 'rtl',
    box: { x: 8, y: 8, width: 140, height: 40 },
    fontSize: 28,
  },
  checks: [{ type: 'ink-min-x', min: 70 }, { type: 'ink-color', hex: wine, min: 20 }, { type: 'ink-color', hex: navy, min: 20 }],
}, {
  runs: [{ text: '가', style: 'emphasis' }, { text: 'W', style: 'plain' }],
  direction: 'rtl',
}, 'attributed-text');

add({
  id: 'layout-axis-horizontal',
  line: 198,
  meaning: 'layout.axis',
  twin: 'positive',
  source: 'HStack',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Horizontal axis places the narrow block to the right of the wide block.',
  authored: {
    axis: 'horizontal',
    children: ['wide', 'narrow'],
    spacing: 8,
    boxes: {
      wide: { width: 70, height: 22, color: navy },
      narrow: { width: 36, height: 22, color: orange },
    },
    origin: { x: 16, y: 16 },
  },
  checks: [sample(112, 27, orange), whiteSample(112, 57)],
}, { axis: 'horizontal', children: ['wide', 'narrow'], spacing: 8 }, 'stack-layout');

add({
  id: 'layout-axis-vertical',
  line: 216,
  meaning: 'layout.axis',
  twin: 'negative',
  source: 'HStack',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Vertical axis places the narrow block below the wide block.',
  authored: {
    axis: 'vertical',
    children: ['wide', 'narrow'],
    spacing: 8,
    boxes: {
      wide: { width: 70, height: 22, color: navy },
      narrow: { width: 36, height: 22, color: orange },
    },
    origin: { x: 16, y: 16 },
  },
  checks: [whiteSample(112, 27), sample(34, 57, orange)],
}, { axis: 'vertical', children: ['wide', 'narrow'], spacing: 8 }, 'stack-layout');

add({
  id: 'layout-grid-span2',
  line: 234,
  meaning: 'layout.grid',
  twin: 'positive',
  source: 'Grid',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Item d occupies the first two tracks.',
  authored: {
    tracks: [32, 32, 32],
    items: ['a', 'b', 'c', 'd'],
    spans: { d: 2 },
    colors: { a: navy, b: orange, c: green, d: wine },
    rowHeight: 20,
    origin: { x: 16, y: 16 },
  },
  checks: [sample(56, 46, wine), sample(20, 26, navy)],
}, {
  tracks: [32, 32, 32],
  items: ['a', 'b', 'c', 'd'],
  spans: { d: 2 },
}, 'collection-layout');

add({
  id: 'layout-grid-span1',
  line: 252,
  meaning: 'layout.grid',
  twin: 'negative',
  source: 'Grid',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'A one-track span leaves the second track of that row empty.',
  authored: {
    tracks: [32, 32, 32],
    items: ['a', 'b', 'c', 'd'],
    spans: { d: 1 },
    colors: { a: navy, b: orange, c: green, d: wine },
    rowHeight: 20,
    origin: { x: 16, y: 16 },
  },
  checks: [whiteSample(56, 46), sample(26, 46, wine)],
}, {
  tracks: [32, 32, 32],
  items: ['a', 'b', 'c', 'd'],
  spans: { d: 1 },
}, 'collection-layout');

add({
  id: 'layout-overlay-positive',
  line: 270,
  meaning: 'layout.overlay',
  twin: 'positive',
  source: 'ZStack',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The child sits at the parent origin plus the child offset.',
  authored: {
    alignment: 'topLeading',
    parent: { x: 28, y: 18, width: 160, height: 90, color: paper },
    child: { x: 24, y: 16, width: 36, height: 20, color: wine },
  },
  checks: [sample(70, 44, wine), sample(170, 96, paper)],
}, {
  children: ['parent', 'child'],
  alignment: 'topLeading',
  offsets: { parent: { x: 28, y: 18 }, child: { x: 24, y: 16 } },
}, 'layered-views');

add({
  id: 'layout-overlay-negative',
  line: 288,
  meaning: 'layout.overlay',
  twin: 'negative',
  source: 'ZStack',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'A negated child offset hangs outside the parent instead of moving inward.',
  authored: {
    alignment: 'topLeading',
    parent: { x: 28, y: 18, width: 160, height: 90, color: paper },
    child: { x: -24, y: -16, width: 36, height: 20, color: wine },
  },
  checks: [sample(22, 12, wine), sample(70, 44, paper)],
}, {
  children: ['parent', 'child'],
  alignment: 'topLeading',
  offsets: { parent: { x: 28, y: 18 }, child: { x: -24, y: -16 } },
}, 'layered-views');

add({
  id: 'text-run-wrap',
  line: 306,
  meaning: 'text.run',
  twin: 'positive',
  source: 'Text',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The sentence wraps to at least two lines inside the fixed width.',
  authored: {
    text: 'Bright maple leaves cover the narrow stone path today',
    font: { family: 'system', size: 17, weight: 'regular' },
    language: 'en',
    direction: 'ltr',
    color: black,
    box: { x: 16, y: 16, width: 160 },
  },
  checks: [{ type: 'bands', x: 16, y: 12, width: 180, height: 100, min: 2, max: 6 }],
}, {
  text: 'Bright maple leaves cover the narrow stone path today',
  font: { family: 'system', size: 17, weight: 'regular' },
  language: 'en',
  direction: 'ltr',
}, 'label-text');

add({
  id: 'text-run-single',
  line: 326,
  meaning: 'text.run',
  twin: 'negative',
  source: 'Text',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The short string stays on one line in the same width.',
  authored: {
    text: 'Maple',
    font: { family: 'system', size: 17, weight: 'regular' },
    language: 'en',
    direction: 'ltr',
    color: black,
    box: { x: 16, y: 16, width: 160 },
  },
  checks: [{ type: 'bands', x: 16, y: 12, width: 180, height: 100, min: 1, max: 1 }],
}, {
  text: 'Maple',
  font: { family: 'system', size: 17, weight: 'regular' },
  language: 'en',
  direction: 'ltr',
}, 'label-text');

add({
  id: 'image-fit-cover',
  line: 346,
  meaning: 'image.fit',
  twin: 'positive',
  source: 'Image',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Cover fills the square and crops the leading orange strip.',
  authored: {
    asset: 'mark-80x40',
    fit: 'cover',
    intrinsicSize: { width: 80, height: 40 },
    png: mark,
    box: { x: 16, y: 16, width: 48, height: 48 },
  },
  checks: [sample(40, 18, navy), sample(18, 40, navy)],
}, {
  asset: 'mark-80x40',
  fit: 'cover',
  intrinsicSize: { width: 80, height: 40 },
}, 'image-content-mode');

add({
  id: 'image-fit-contain',
  line: 364,
  meaning: 'image.fit',
  twin: 'negative',
  source: 'Image',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Contain letterboxes the 2:1 asset and keeps the leading orange strip.',
  authored: {
    asset: 'mark-80x40',
    fit: 'contain',
    intrinsicSize: { width: 80, height: 40 },
    png: mark,
    box: { x: 16, y: 16, width: 48, height: 48 },
  },
  checks: [whiteSample(40, 18), sample(18, 40, orange)],
}, {
  asset: 'mark-80x40',
  fit: 'contain',
  intrinsicSize: { width: 80, height: 40 },
}, 'image-content-mode');

add({
  id: 'control-edit-value',
  line: 382,
  meaning: 'control.edit',
  twin: 'positive',
  source: 'TextField',
  capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
  assertion: 'The field shows the value Oak.',
  authored: {
    value: 'Oak',
    hint: 'Species',
    enabled: true,
    box: { x: 16, y: 16, width: 180, height: 34 },
    fontSize: 17,
  },
  checks: [{ type: 'semantic', field: 'text', equals: 'Oak' }, { type: 'semantic', field: 'placeholder', equals: 'Species' }, { type: 'nonblank-min', min: 100 }],
}, { value: 'Oak', hint: 'Species', enabled: true }, 'text-field');

add({
  id: 'control-edit-hint',
  line: 398,
  meaning: 'control.edit',
  twin: 'negative',
  source: 'TextField',
  capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
  assertion: 'An empty value keeps the hint and does not invent Oak.',
  authored: {
    value: '',
    hint: 'Species',
    enabled: true,
    box: { x: 16, y: 16, width: 180, height: 34 },
    fontSize: 17,
  },
  checks: [{ type: 'semantic', field: 'text', equals: '' }, { type: 'semantic', field: 'placeholder', equals: 'Species' }, { type: 'nonblank-min', min: 100 }],
}, { value: '', hint: 'Species', enabled: true }, 'text-field');

add({
  id: 'control-action-disabled',
  line: 414,
  meaning: 'control.action',
  twin: 'positive',
  source: 'Button',
  capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
  assertion: 'The Save button is disabled.',
  authored: {
    label: 'Save',
    enabled: false,
    action: 'save',
    box: { x: 16, y: 16, width: 120, height: 36 },
  },
  checks: [{ type: 'semantic', field: 'enabled', equals: false }, { type: 'nonblank-min', min: 30 }],
}, { label: 'Save', enabled: false, action: 'save' }, 'button');

add({
  id: 'control-action-enabled',
  line: 430,
  meaning: 'control.action',
  twin: 'negative',
  source: 'Button',
  capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
  assertion: 'The same label is enabled.',
  authored: {
    label: 'Save',
    enabled: true,
    action: 'save',
    box: { x: 16, y: 16, width: 120, height: 36 },
  },
  checks: [{ type: 'semantic', field: 'enabled', equals: true }, { type: 'nonblank-min', min: 30 }],
}, { label: 'Save', enabled: true, action: 'save' }, 'button');

const listItems = {
  k0: 'Alder',
  k1: 'Ash',
  k2: 'Birch',
};

function listCase(id, line, twin, assertion, keys, order) {
  const items = keys.map((key) => ({ key, title: listItems[key] }));
  add({
    id,
    line,
    meaning: 'list.items',
    twin,
    source: 'List',
    capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
    assertion,
    authored: {
      items,
      origin: { x: 16, y: 16 },
      rowHeight: 36,
      chips: { k0: wine, k1: navy, k2: orange },
    },
    checks: [{ type: 'semantic', field: 'order', equals: order }, { type: 'nonblank-min', min: 50 }],
  }, { items, keys }, 'table-rows');
}

listCase('list-before', 460, 'state', 'Before the insert, Ash then Birch stay on their keys.', ['k1', 'k2'], ['k1', 'k2']);
listCase('list-after', 461, 'positive', 'After inserting Alder, Ash and Birch keep their keys and follow the new key.', ['k0', 'k1', 'k2'], ['k0', 'k1', 'k2']);
listCase('list-reversed', 462, 'negative', 'Key order, not the title sort, decides the rows.', ['k2', 'k1'], ['k2', 'k1']);

add({
  id: 'scroll-offset',
  line: 466,
  meaning: 'scroll.axis',
  twin: 'positive',
  source: 'ScrollView',
  capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
  assertion: 'Offset 52 hides the leading navy band and shows the orange band.',
  authored: {
    bands: [
      { y: 0, height: 24, color: navy },
      { y: 64, height: 24, color: orange },
    ],
    axis: 'vertical',
    offset: 52,
    content: { width: 90, height: 168 },
    viewport: { x: 16, y: 16, width: 90, height: 48 },
  },
  checks: [whiteSample(36, 24), sample(36, 36, orange)],
}, { axis: 'vertical', offset: 52, content: { width: 90, height: 168 } }, 'scroll-container');

add({
  id: 'scroll-rest',
  line: 486,
  meaning: 'scroll.axis',
  twin: 'negative',
  source: 'ScrollView',
  capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
  assertion: 'Offset zero keeps the navy band at the top of the port.',
  authored: {
    bands: [
      { y: 0, height: 24, color: navy },
      { y: 64, height: 24, color: orange },
    ],
    axis: 'vertical',
    offset: 0,
    content: { width: 90, height: 168 },
    viewport: { x: 16, y: 16, width: 90, height: 48 },
  },
  checks: [sample(36, 24, navy)],
}, { axis: 'vertical', offset: 0, content: { width: 90, height: 168 } }, 'scroll-container');

function navCase(id, line, twin, assertion, destination, trace) {
  add({
    id,
    line,
    meaning: 'navigation.destination',
    twin,
    source: 'NavigationLink',
    capture: { swiftui: 'hosting-layer', uikit: 'layer-render' },
    assertion,
    authored: {
      destination,
      arguments: { id: 'oak' },
      trace,
      rootColor: paper,
      detailColor: navy,
    },
    checks: [
      { type: 'semantic', field: 'visible', equals: destination },
      { type: 'semantic', field: 'trace', equals: trace },
      { type: 'nonblank-min', min: 100 },
    ],
  }, { destination, arguments: { id: 'oak' } }, 'push-controller');
}

navCase('nav-pushed', 514, 'positive', 'The stack shows the detail for argument oak.', 'detail', ['root', 'detail']);
navCase('nav-back', 515, 'state', 'Pop returns to root after the detail was pushed.', 'root', ['root', 'detail', 'root']);
navCase('nav-root', 516, 'negative', 'The same argument does not push when the destination is root.', 'root', ['root']);

add({
  id: 'style-winner-padding-background',
  line: 520,
  meaning: 'style.winner',
  twin: 'positive',
  source: 'modifier-chain',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Background outside padding paints the padding navy.',
  authored: {
    declarations: [{ property: 'padding', value: 12 }, { property: 'background', color: navy }],
    scope: 'view',
    content: { width: 36, height: 18, color: orange },
    origin: { x: 16, y: 16 },
  },
  checks: [sample(18, 18, navy), sample(34, 34, orange)],
}, {
  declarations: [{ property: 'padding', value: 12 }, { property: 'background', color: navy }],
  scope: 'view',
}, 'apply-setter');

add({
  id: 'style-winner-background-padding',
  line: 536,
  meaning: 'style.winner',
  twin: 'negative',
  source: 'modifier-chain',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Padding outside background leaves the padding clear.',
  authored: {
    declarations: [{ property: 'background', color: navy }, { property: 'padding', value: 12 }],
    scope: 'view',
    content: { width: 36, height: 18, color: orange },
    origin: { x: 16, y: 16 },
  },
  checks: [whiteSample(18, 18), sample(34, 34, orange)],
}, {
  declarations: [{ property: 'background', color: navy }, { property: 'padding', value: 12 }],
  scope: 'view',
}, 'apply-setter');

const inkBox = { x: 16, y: 16, width: 48, height: 24 };
const lengthParent = { x: 16, y: 16, width: 180, height: 16, color: navy };
const lengthChild = { y: 40, height: 16, color: orange };

add({
  id: 'style-default-inherit',
  line: 680,
  meaning: 'style.default',
  twin: 'positive',
  source: 'EnvironmentValues',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The swatch color is the value read from ProbeInkKey after the source supplies navy.',
  oracle: {
    probe: 'ProbeInkKey',
    backend: 'image-renderer',
    reads: '@Environment(\\.probeInk)',
    supplies: navy,
    defaultValue: black,
  },
  authored: {
    property: 'color',
    policy: 'inherit',
    inheritedValue: navy,
    initial: black,
    box: inkBox,
  },
  checks: [
    sample(30, 28, navy),
    { type: 'semantic', field: 'resolved', equals: navy },
    splitSemantic('probe', 'ProbeInkKey', 'resolve-trait'),
  ],
}, { property: 'color', policy: 'inherit', inheritedValue: navy }, 'resolve-trait');

add({
  id: 'style-default-initial',
  line: 706,
  meaning: 'style.default',
  twin: 'negative',
  source: 'EnvironmentValues',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'With no supplied value, the swatch color is ProbeInkKey.defaultValue black.',
  oracle: {
    probe: 'ProbeInkKey',
    backend: 'image-renderer',
    reads: '@Environment(\\.probeInk)',
    supplies: null,
    defaultValue: black,
  },
  authored: {
    property: 'color',
    policy: 'initial',
    inheritedValue: navy,
    initial: black,
    box: inkBox,
  },
  checks: [
    sample(30, 28, black),
    { type: 'semantic', field: 'resolved', equals: black },
    splitSemantic('probe', 'ProbeInkKey', 'resolve-trait'),
  ],
}, { property: 'color', policy: 'initial', inheritedValue: navy }, 'resolve-trait');

addPlanOnly({
  id: 'style-default-plan-only',
  line: 732,
  meaning: 'style.default',
  twin: 'plan-only',
  source: 'EnvironmentValues',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The supplied environment stays navy while plan.fields.policy initial paints black.',
  oracle: {
    probe: 'ProbeInkKey',
    backend: 'image-renderer',
    reads: '@Environment(\\.probeInk)',
    heldSource: 'style-default-inherit',
    planMutation: { policy: 'initial' },
  },
  authored: {
    property: 'color',
    policy: 'inherit',
    inheritedValue: navy,
    initial: black,
    box: inkBox,
  },
  checks: [
    splitSample(30, 28, navy, black),
    splitSemantic('resolved', navy, black),
    splitSemantic('probe', 'ProbeInkKey', 'resolve-trait'),
  ],
}, { property: 'color', policy: 'inherit', inheritedValue: navy }, 'resolve-trait', { policy: 'initial' });

add({
  id: 'length-percent',
  line: 760,
  meaning: 'length.resolve',
  twin: 'positive',
  source: 'frame.dimension',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'GeometryReader proposal width 180 times one half is 90 points, so x=110 stays white.',
  oracle: {
    probe: 'GeometryReader',
    backend: 'image-renderer',
    reads: 'proxy.size.width * fraction inside a 180-point frame',
    fraction: 0.5,
  },
  authored: {
    value: 50,
    unit: '%',
    reference: 'parent-content-width',
    parent: lengthParent,
    child: lengthChild,
  },
  checks: [
    sample(36, 48, orange),
    sample(86, 48, orange),
    whiteSample(110, 48),
    { type: 'semantic', field: 'resolved', equals: 90 },
    { type: 'semantic', field: 'proposed', equals: 180 },
    splitSemantic('probe', 'GeometryReader', 'constrain-points'),
  ],
}, { value: 50, unit: '%', reference: 'parent-content-width' }, 'constrain-points');

add({
  id: 'length-point',
  line: 790,
  meaning: 'length.resolve',
  twin: 'negative',
  source: 'frame.dimension',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'A 50-point frame ignores the parent proposal.',
  oracle: {
    probe: 'frame-points',
    backend: 'image-renderer',
    reads: 'frame(width: value) without GeometryReader',
  },
  authored: {
    value: 50,
    unit: 'pt',
    reference: 'parent-content-width',
    parent: lengthParent,
    child: lengthChild,
  },
  checks: [
    sample(36, 48, orange),
    whiteSample(86, 48),
    { type: 'semantic', field: 'resolved', equals: 50 },
    { type: 'semantic', field: 'proposed', equals: 'not-read' },
    splitSemantic('probe', 'frame-points', 'constrain-points'),
  ],
}, { value: 50, unit: 'pt', reference: 'parent-content-width' }, 'constrain-points');

addPlanOnly({
  id: 'length-plan-only',
  line: 816,
  meaning: 'length.resolve',
  twin: 'plan-only',
  source: 'frame.dimension',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The same GeometryReader fraction stays 90 points while plan.fields.unit pt paints 50.',
  oracle: {
    probe: 'GeometryReader',
    backend: 'image-renderer',
    reads: 'proxy.size.width * fraction inside a 180-point frame',
    heldSource: 'length-percent',
    planMutation: { unit: 'pt' },
  },
  authored: {
    value: 50,
    unit: '%',
    reference: 'parent-content-width',
    parent: lengthParent,
    child: lengthChild,
  },
  checks: [
    sample(36, 48, orange),
    splitSample(86, 48, orange, '#ffffff'),
    whiteSample(110, 48),
    splitSemantic('resolved', 90, 50),
    splitSemantic('probe', 'GeometryReader', 'constrain-points'),
  ],
}, { value: 50, unit: '%', reference: 'parent-content-width' }, 'constrain-points', { unit: 'pt' });

add({
  id: 'paint-order-blue-front',
  line: 608,
  meaning: 'paint.order',
  twin: 'positive',
  source: 'zIndex',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'The higher depth paints the overlap.',
  authored: {
    children: ['red', 'blue'],
    depth: { red: 0, blue: 1 },
    rects: {
      red: { x: 16, y: 16, width: 70, height: 50, color: orange },
      blue: { x: 46, y: 36, width: 70, height: 50, color: navy },
    },
  },
  checks: [sample(70, 52, navy), sample(24, 24, orange)],
}, { children: ['red', 'blue'], depth: { red: 0, blue: 1 } }, 'order-layers');

add({
  id: 'paint-order-red-front',
  line: 624,
  meaning: 'paint.order',
  twin: 'negative',
  source: 'zIndex',
  capture: { swiftui: 'image-renderer', uikit: 'layer-render' },
  assertion: 'Reversing depth paints the overlap with the other sibling.',
  authored: {
    children: ['red', 'blue'],
    depth: { red: 1, blue: 0 },
    rects: {
      red: { x: 16, y: 16, width: 70, height: 50, color: orange },
      blue: { x: 46, y: 36, width: 70, height: 50, color: navy },
    },
  },
  checks: [sample(70, 52, orange), sample(80, 70, navy)],
}, { children: ['red', 'blue'], depth: { red: 1, blue: 0 } }, 'order-layers');

function whiteSample(x, y) {
  return { type: 'sample', x, y, rgb: [255, 255, 255], tolerance: 0 };
}

const meanings = [...new Set(cases.map((item) => item.meaning))];
if (meanings.length !== 16) throw new Error(`expected 16 meanings, got ${meanings.length}`);

const document = {
  registry: 'experiments/platform-style-rules/registry.mjs',
  frozen: true,
  viewports,
  scale: 1,
  background: '#ffffff',
  mismatch: 'max channel absolute difference > 20',
  nonblank: 'any channel < 250',
  region: { x: 0, y: 0, width: 360, height: 300 },
  fixedInputs: {
    colorScheme: 'light',
    dynamicType: 'large',
    locale: 'en_US',
    font: 'simulator SF system face at the stated point size; no font file is pinned in the repo',
    scale: 1,
    background: '#ffffff',
    imageAsset: '80×40 PNG, left 10 px #c4521a, remainder #123a73, embedded as authored.png',
    listRowHeight: 36,
    textWidth: 160,
    parentWidthForPercent: 180,
    initialColor: black,
    probeInkDefault: black,
    scrollInsetAdjustment: 'never',
  },
  oracles: {
    'style.default': 'SwiftUI paints @Environment(\\.probeInk). ProbeInkKey.defaultValue is #000000. policy inherit attaches .environment(\\.probeInk, inheritedValue). policy initial attaches nothing. UIKit resolve-trait reads plan.fields.policy and does not read the environment. style-default-plan-only keeps the inherit source and changes only plan.fields.policy to initial after lowering.',
    'length.resolve': 'SwiftUI percent is GeometryReader { proxy in frame(width: proxy.size.width * value/100) } proposed by a 180-point frame. SwiftUI points are frame(width: value) and do not read a proposal. UIKit constrain-points computes its own constant from plan.fields. length-plan-only keeps the percent source and changes only plan.fields.unit to pt after lowering. A shared resolvedLength helper is not used.',
  },
  notCovered: {
    'flow.block': ['margin-collapse', 'adaptive-spacing', 'constraint-priorities', 'weight-distribution'],
    'flow.inline': ['anonymous-boxes', 'inline-view-limit', 'attachment-metrics', 'bidi reordering of strong RTL characters', 'Text concatenation ignored layoutDirection in a spike; both arms use a horizontal run stack so direction moves the pair'],
    'layout.axis': ['flex-basis-and-shrink', 'layout-priority', 'distribution', 'weighted-measurement'],
    'layout.grid': ['track-sizing beyond the frozen tracks', 'lazy-track-policy', 'custom-layout-callback'],
    'layout.overlay': ['size-proposal', 'constraints', 'width height and color do not survive lowering'],
    'text.run': ['dynamic-type', 'opsz', 'fallback fonts', 'font features', 'identical line-break positions'],
    'image.fit': ['resizability-and-scale beyond content mode', 'asset scale other than 1x', 'unspecified height from the layout engine'],
    'control.edit': ['focus', 'IME', 'environment-style', 'native-insets', 'ua chrome'],
    'control.action': ['role-and-style', 'configuration-insets', 'touch-target', 'the action is recorded and not invoked'],
    'list.items': ['markers', 'cell-reuse recycling', 'separators as a scored pixel feature', 'offscreen realization'],
    'scroll.axis': ['safe-area', 'bounce', 'adjusted-insets', 'nested clipping'],
    'navigation.destination': ['history', 'bound-path versus imperative stack animation', 'interactive pop'],
    'style.winner': ['origin-layer-specificity', 'selector ranking', 'declarations other than padding and background'],
    'style.default': ['environment-scope beyond this view', 'trait-scope', 'properties other than color', 'ProbeInkKey is a fixture key, not the system color environment'],
    'length.resolve': ['constraint-priority', 'em rem and viewport units', 'parent negotiation beyond the frozen 180-point width', 'the point twin does not read a proposal'],
    'paint.order': ['context isolation', 'layer.render ignores CALayer.zPosition; the UIKit handler also reorders subviews by depth'],
  },
  cases,
};

const destination = process.argv[2];
if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} cases=${cases.length} meanings=${meanings.length}`);
