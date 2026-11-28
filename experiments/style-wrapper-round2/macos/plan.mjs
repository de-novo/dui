// Frozen before capture. Do not edit fixture numbers to improve a measured score.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { deflateSync, crc32 } from 'node:zlib';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const sourcePlatform = 'macos-swiftui';
const targetPlatform = 'appkit';
const file = 'experiments/style-wrapper-round2/macos/plan.mjs';
const registry = compile();

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];
const font = { name: 'Helvetica', size: 21 };
const background = '#ffffff';
const navy = '#1f4e79';
const rust = '#c4492c';
const green = '#2f6f4e';
const paper = '#e7e1d6';
const mark = '#921c36';
const ink = '#111111';

function png(width, height, pixels) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y += 1) {
    const row = y * (width * 4 + 1);
    raw[row] = 0;
    pixels.copy(raw, row + 1, y * width * 4, (y + 1) * width * 4);
  }
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const head = Buffer.alloc(4);
    head.writeUInt32BE(data.length);
    const sum = Buffer.alloc(4);
    sum.writeUInt32BE(crc32(body) >>> 0);
    return Buffer.concat([head, body, sum]);
  };
  return Buffer.concat([
    signature,
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function fill(pixels, width, x, y, w, h, hex) {
  const red = parseInt(hex.slice(1, 3), 16);
  const greenChannel = parseInt(hex.slice(3, 5), 16);
  const blue = parseInt(hex.slice(5, 7), 16);
  for (let row = y; row < y + h; row += 1) {
    for (let column = x; column < x + w; column += 1) {
      const index = (row * width + column) * 4;
      pixels[index] = red;
      pixels[index + 1] = greenChannel;
      pixels[index + 2] = blue;
      pixels[index + 3] = 255;
    }
  }
}

const asset = { width: 32, height: 24, background: '#f4f0e6' };
const assetPixels = Buffer.alloc(asset.width * asset.height * 4);
fill(assetPixels, asset.width, 0, 0, asset.width, asset.height, asset.background);
fill(assetPixels, asset.width, 0, 0, 6, 6, '#ff0000');
fill(assetPixels, asset.width, 26, 0, 6, 6, '#0000ff');
fill(assetPixels, asset.width, 0, 18, 6, 6, '#00aa00');
fill(assetPixels, asset.width, 26, 18, 6, 6, ink);
fill(assetPixels, asset.width, 8, 14, 4, 4, '#ff00ff');

function rect(x, y, width, height) {
  return { x, y, width, height };
}

function sample(x, y, color) {
  return { x, y, color };
}

function build(meaning, id, role, operation, values, fixed, expect, line) {
  const location = { file, line, fixture: `${meaning}/${id}` };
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
    throw new Error(`${meaning}/${id}: missing semantic diagnostics ${JSON.stringify(losses)}`);
  }
  const row = rules.find((item) => item.id === meaning);
  const sourceCell = row.platforms[sourcePlatform];
  const targetCell = row.platforms[targetPlatform];
  if (sourceCell.read !== operation) throw new Error(`${meaning}/${id}: ${operation} is not the live read ${sourceCell.read}`);
  if (plan.operation !== targetCell.draw) throw new Error(`${meaning}/${id}: lowered ${plan.operation} is not the live draw ${targetCell.draw}`);
  return {
    meaning,
    id,
    role,
    sourceDeclaration: { platform: sourcePlatform, operation, values },
    consumed: Object.keys(fact.fields),
    dropped: fact.diagnostics.filter((item) => item.code === 'platform-specific-field').map((item) => item.field),
    fact,
    plan,
    column: {
      source: { read: sourceCell.read, draw: sourceCell.draw, loss: sourceCell.loss },
      target: { read: targetCell.read, draw: targetCell.draw, loss: targetCell.loss },
    },
    fixed,
    expect,
  };
}

const blockFixed = {
  origin: { x: 24, y: 20 },
  children: [
    { id: 'a', width: 72, height: 28, color: navy },
    { id: 'b', width: 72, height: 36, color: rust },
  ],
};
function blockExpect(spacing) {
  const [a, b] = blockFixed.children;
  const ay = blockFixed.origin.y;
  const by = ay + a.height + spacing;
  return {
    pixels: 'geometry',
    inks: [
      { color: a.color, rect: rect(blockFixed.origin.x, ay, a.width, a.height) },
      { color: b.color, rect: rect(blockFixed.origin.x, by, b.width, b.height) },
    ],
    samples: [
      sample(blockFixed.origin.x + 4, ay + 4, a.color),
      sample(blockFixed.origin.x + 4, by + 4, b.color),
    ],
  };
}

const axisFixed = {
  origin: { x: 20, y: 36 },
  children: [
    { id: 'a', width: 40, height: 24, color: navy },
    { id: 'b', width: 64, height: 24, color: rust },
  ],
};
function axisExpect(spacing) {
  const [a, b] = axisFixed.children;
  return {
    pixels: 'geometry',
    inks: [
      { color: a.color, rect: rect(axisFixed.origin.x, axisFixed.origin.y, a.width, a.height) },
      { color: b.color, rect: rect(axisFixed.origin.x + a.width + spacing, axisFixed.origin.y, b.width, b.height) },
    ],
    samples: [
      sample(axisFixed.origin.x + 4, axisFixed.origin.y + 4, a.color),
      sample(axisFixed.origin.x + a.width + spacing + 4, axisFixed.origin.y + 4, b.color),
    ],
  };
}

const gridFixed = { origin: { x: 16, y: 16 }, rowHeight: 20, gap: 8, colors: [navy, rust, green] };
function gridExpect(span) {
  const [first, second] = [36, 60];
  const spanWidth = span === 2 ? first + gridFixed.gap + second : first;
  const y2 = gridFixed.origin.y + gridFixed.rowHeight + gridFixed.gap;
  return {
    pixels: 'geometry',
    inks: [
      { color: navy, rect: rect(gridFixed.origin.x, gridFixed.origin.y, first, gridFixed.rowHeight) },
      { color: rust, rect: rect(gridFixed.origin.x + first + gridFixed.gap, gridFixed.origin.y, second, gridFixed.rowHeight) },
      { color: green, rect: rect(gridFixed.origin.x, y2, spanWidth, gridFixed.rowHeight) },
    ],
    samples: [
      sample(gridFixed.origin.x + 2, gridFixed.origin.y + 2, navy),
      sample(gridFixed.origin.x + first + gridFixed.gap + 2, gridFixed.origin.y + 2, rust),
      sample(gridFixed.origin.x + 2, y2 + 2, green),
      sample(gridFixed.origin.x + first + 4, y2 + 2, span === 2 ? green : background),
    ],
  };
}

const overlayParent = { x: 28, y: 18, width: 160, height: 90, color: paper };
const overlayChild = { width: 36, height: 20, color: mark };
function overlayExpect(child, clip) {
  const visual = rect(overlayParent.x + child.x, overlayParent.y + child.y, overlayChild.width, overlayChild.height);
  let childInk = visual;
  if (clip === 'bounds') {
    const x0 = Math.max(visual.x, overlayParent.x);
    const y0 = Math.max(visual.y, overlayParent.y);
    const x1 = Math.min(visual.x + visual.width, overlayParent.x + overlayParent.width);
    const y1 = Math.min(visual.y + visual.height, overlayParent.y + overlayParent.height);
    childInk = rect(x0, y0, x1 - x0, y1 - y0);
  }
  return {
    pixels: 'geometry',
    inks: [
      { color: overlayParent.color, rect: rect(overlayParent.x, overlayParent.y, overlayParent.width, overlayParent.height) },
      { color: overlayChild.color, rect: childInk },
    ],
    samples: [
      sample(overlayParent.x + overlayParent.width - 8, overlayParent.y + overlayParent.height - 8, overlayParent.color),
      sample(Math.floor(childInk.x + childInk.width / 2), Math.floor(childInk.y + childInk.height / 2), overlayChild.color),
    ],
  };
}

const imageBox = rect(18, 16, 48, 32);
const cases = [
  build('flow.block', 'positive', 'semantic', 'VStack', {
    children: ['a', 'b'], spacing: 12, origin: blockFixed.origin, paint: blockFixed.children,
  }, blockFixed, blockExpect(12), 1),
  build('flow.block', 'negative-spacing', 'semantic', 'VStack', {
    children: ['a', 'b'], spacing: -8, origin: blockFixed.origin, paint: blockFixed.children,
  }, blockFixed, blockExpect(-8), 2),

  build('flow.inline', 'positive', 'text', 'Text.concat', {
    runs: [{ text: '한', color: navy }, { text: 'A', color: rust }], direction: 'ltr', font, origin: { x: 20, y: 24 },
  }, { origin: { x: 20, y: 24 }, font }, { pixels: 'text' }, 3),
  build('flow.inline', 'reversed-runs', 'text', 'Text.concat', {
    runs: [{ text: 'A', color: rust }, { text: '한', color: navy }], direction: 'ltr', font, origin: { x: 20, y: 24 },
  }, { origin: { x: 20, y: 24 }, font }, { pixels: 'text' }, 4),
  build('flow.inline', 'rtl', 'text', 'Text.concat', {
    runs: [{ text: '한', color: navy }, { text: 'A', color: rust }], direction: 'rtl', font, origin: { x: 20, y: 24 },
  }, { origin: { x: 20, y: 24 }, font }, { pixels: 'text' }, 5),

  build('layout.axis', 'positive', 'semantic', 'HStack', {
    axis: 'horizontal', children: ['a', 'b'], spacing: 16, origin: axisFixed.origin, paint: axisFixed.children,
  }, axisFixed, axisExpect(16), 6),
  build('layout.axis', 'negative-spacing', 'semantic', 'HStack', {
    axis: 'horizontal', children: ['a', 'b'], spacing: -10, origin: axisFixed.origin, paint: axisFixed.children,
  }, axisFixed, axisExpect(-10), 7),

  build('layout.grid', 'positive', 'semantic', 'Grid', {
    tracks: [36, 60], items: ['a', 'b', 'c'], spans: [1, 1, 2], origin: gridFixed.origin, gap: gridFixed.gap, rowHeight: gridFixed.rowHeight, colors: gridFixed.colors,
  }, gridFixed, gridExpect(2), 8),
  build('layout.grid', 'span-one', 'semantic', 'Grid', {
    tracks: [36, 60], items: ['a', 'b', 'c'], spans: [1, 1, 1], origin: gridFixed.origin, gap: gridFixed.gap, rowHeight: gridFixed.rowHeight, colors: gridFixed.colors,
  }, gridFixed, gridExpect(1), 9),

  build('layout.overlay', 'positive', 'semantic', 'ZStack', {
    children: ['parent', 'child'], alignment: 'topLeading', childClip: 'visible',
    offsets: { parent: { x: overlayParent.x, y: overlayParent.y }, child: { x: 24, y: 16 } },
    paint: { parent: overlayParent, child: { ...overlayChild, x: 24, y: 16 } },
  }, { parent: overlayParent, child: { ...overlayChild, x: 24, y: 16 } }, overlayExpect({ x: 24, y: 16 }, 'visible'), 10),
  build('layout.overlay', 'negative-origin', 'semantic', 'ZStack', {
    children: ['parent', 'child'], alignment: 'topLeading', childClip: 'visible',
    offsets: { parent: { x: overlayParent.x, y: overlayParent.y }, child: { x: -24, y: -16 } },
    paint: { parent: overlayParent, child: { ...overlayChild, x: -24, y: -16 } },
  }, { parent: overlayParent, child: { ...overlayChild, x: -24, y: -16 } }, overlayExpect({ x: -24, y: -16 }, 'visible'), 11),
  build('layout.overlay', 'clipped-negative', 'semantic', 'ZStack', {
    children: ['parent', 'child'], alignment: 'topLeading', childClip: 'bounds',
    offsets: { parent: { x: overlayParent.x, y: overlayParent.y }, child: { x: -24, y: -16 } },
    paint: { parent: overlayParent, child: { ...overlayChild, x: -24, y: -16 } },
  }, { parent: overlayParent, child: { ...overlayChild, x: -24, y: -16 } }, overlayExpect({ x: -24, y: -16 }, 'bounds'), 12),
  build('layout.overlay', 'unflipped-y', 'coordinate-negative', 'ZStack', {
    children: ['parent', 'child'], alignment: 'topLeading', childClip: 'visible',
    offsets: { parent: { x: overlayParent.x, y: overlayParent.y }, child: { x: 24, y: 16 } },
    paint: { parent: overlayParent, child: { ...overlayChild, x: 24, y: 16 } },
  }, { parent: overlayParent, child: { ...overlayChild, x: 24, y: 16 }, appkitFlipped: false }, { pixels: 'coordinate-negative', samples: [sample(overlayParent.x + 8, overlayParent.y + 8, overlayParent.color)] }, 13),

  build('text.run', 'positive', 'text', 'Text', {
    text: 'Ag', font, language: 'en', direction: 'ltr', origin: { x: 20, y: 24 }, color: navy,
  }, { origin: { x: 20, y: 24 }, color: navy }, { pixels: 'text' }, 14),
  build('text.run', 'other-text', 'text', 'Text', {
    text: 'WW', font, language: 'en', direction: 'ltr', origin: { x: 20, y: 24 }, color: navy,
  }, { origin: { x: 20, y: 24 }, color: navy }, { pixels: 'text' }, 15),

  build('image.fit', 'none', 'semantic', 'Image.resizable', {
    asset: 'asset-marks.png', fit: 'none', intrinsicSize: { width: asset.width, height: asset.height },
    box: imageBox,
  }, { box: imageBox, asset: 'asset-marks.png' }, {
    pixels: 'geometry',
    inks: [{ color: '#ff0000', rect: rect(imageBox.x, imageBox.y, 6, 6) }],
    samples: [
      sample(imageBox.x + 1, imageBox.y + 1, '#ff0000'),
      sample(imageBox.x + 27, imageBox.y + 1, '#0000ff'),
      sample(imageBox.x + 9, imageBox.y + 15, '#ff00ff'),
      sample(imageBox.x + asset.width + 2, imageBox.y + 2, background),
    ],
  }, 16),
  build('image.fit', 'fill', 'semantic', 'Image.resizable', {
    asset: 'asset-marks.png', fit: 'fill', intrinsicSize: { width: asset.width, height: asset.height },
    box: imageBox,
  }, { box: imageBox, asset: 'asset-marks.png' }, {
    pixels: 'reported',
    samples: [sample(imageBox.x + 1, imageBox.y + 1, '#ff0000')],
  }, 17),

  build('control.edit', 'positive', 'symbolic', 'TextField', {
    value: 'Hi', hint: 'Name', enabled: true, frame: rect(16, 16, 140, 28),
  }, { frame: rect(16, 16, 140, 28), fontSize: 13 }, { pixels: 'symbolic', symbolic: ['value', 'hint', 'enabled'] }, 18),
  build('control.edit', 'disabled', 'symbolic', 'TextField', {
    value: 'Hi', hint: 'Name', enabled: false, frame: rect(16, 16, 140, 28),
  }, { frame: rect(16, 16, 140, 28), fontSize: 13 }, { pixels: 'symbolic', symbolic: ['value', 'hint', 'enabled'] }, 19),

  build('control.action', 'positive', 'symbolic', 'Button', {
    label: 'Go', enabled: true, action: 'submit', frame: rect(16, 16, 80, 28),
  }, { frame: rect(16, 16, 80, 28) }, { pixels: 'symbolic', symbolic: ['label', 'enabled'], unverified: ['action', 'ime'] }, 20),
  build('control.action', 'disabled', 'symbolic', 'Button', {
    label: 'Go', enabled: false, action: 'submit', frame: rect(16, 16, 80, 28),
  }, { frame: rect(16, 16, 80, 28) }, { pixels: 'symbolic', symbolic: ['label', 'enabled'], unverified: ['action'] }, 21),

  build('list.items', 'positive', 'symbolic', 'List', {
    items: [{ key: 'k1', title: 'One', color: navy }, { key: 'k2', title: 'Two', color: rust }],
    keys: ['k1', 'k2'], frame: rect(16, 16, 140, 80), rowHeight: 22,
  }, { frame: rect(16, 16, 140, 80), rowHeight: 22 }, { pixels: 'symbolic', symbolic: ['keys'], unverified: ['identity', 'reuse'] }, 22),
  build('list.items', 'reversed-keys', 'symbolic', 'List', {
    items: [{ key: 'k2', title: 'Two', color: rust }, { key: 'k1', title: 'One', color: navy }],
    keys: ['k2', 'k1'], frame: rect(16, 16, 140, 80), rowHeight: 22,
  }, { frame: rect(16, 16, 140, 80), rowHeight: 22 }, { pixels: 'symbolic', symbolic: ['keys'], unverified: ['identity', 'reuse'] }, 23),

  build('scroll.axis', 'positive', 'semantic', 'ScrollView', {
    axis: 'vertical', offset: { x: 0, y: 36 }, content: { width: 80, height: 120 },
    frame: rect(16, 16, 80, 36),
  }, {
    frame: rect(16, 16, 80, 36),
    bands: [{ y: 0, height: 36, color: navy }, { y: 36, height: 36, color: rust }, { y: 72, height: 48, color: green }],
  }, {
    pixels: 'geometry',
    samples: [sample(20, 20, rust)],
    inks: [{ color: rust, rect: rect(16, 16, 80, 36) }],
  }, 24),
  build('scroll.axis', 'zero-offset', 'semantic', 'ScrollView', {
    axis: 'vertical', offset: { x: 0, y: 0 }, content: { width: 80, height: 120 },
    frame: rect(16, 16, 80, 36),
  }, {
    frame: rect(16, 16, 80, 36),
    bands: [{ y: 0, height: 36, color: navy }, { y: 36, height: 36, color: rust }, { y: 72, height: 48, color: green }],
  }, {
    pixels: 'geometry',
    samples: [sample(20, 20, navy)],
    inks: [{ color: navy, rect: rect(16, 16, 80, 36) }],
  }, 25),
  build('scroll.axis', 'unflipped-document', 'coordinate-negative', 'ScrollView', {
    axis: 'vertical', offset: { x: 0, y: 36 }, content: { width: 80, height: 120 },
    frame: rect(16, 16, 80, 36),
  }, {
    frame: rect(16, 16, 80, 36),
    appkitFlipped: false,
    bands: [{ y: 0, height: 36, color: navy }, { y: 36, height: 36, color: rust }, { y: 72, height: 48, color: green }],
  }, { pixels: 'coordinate-negative', samples: [sample(20, 20, rust)] }, 26),

  build('navigation.destination', 'detail', 'symbolic', 'NavigationSplitView', {
    destination: 'detail', arguments: { id: '7' },
  }, {
    selection: 'detail',
    destinations: { detail: { title: 'Detail', color: navy }, other: { title: 'Other', color: green } },
    split: { x: 16, y: 16, sidebar: 120, detail: 160, height: 140 },
  }, { pixels: 'symbolic', symbolic: ['selection'], unverified: ['route-arguments', 'back-stack', 'click-activation'] }, 27),
  build('navigation.destination', 'other', 'symbolic', 'NavigationSplitView', {
    destination: 'other', arguments: { id: '7' },
  }, {
    selection: 'other',
    destinations: { detail: { title: 'Detail', color: navy }, other: { title: 'Other', color: green } },
    split: { x: 16, y: 16, sidebar: 120, detail: 160, height: 140 },
  }, { pixels: 'symbolic', symbolic: ['selection'], unverified: ['route-arguments', 'back-stack', 'click-activation'] }, 28),

  build('style.winner', 'padding-then-background', 'reported', 'ViewModifier.chain', {
    declarations: [{ property: 'padding', value: 10 }, { property: 'background', value: navy }],
    scope: 'child', content: { width: 40, height: 24, color: rust }, origin: { x: 16, y: 16 },
  }, { origin: { x: 16, y: 16 }, content: { width: 40, height: 24, color: rust } }, {
    pixels: 'reported',
    note: 'SwiftUI wraps. AppKit apply-setter keeps the last property on one view and does not grow a wrapper.',
    referenceSamples: [sample(18, 18, navy), sample(30, 30, rust)],
  }, 29),
  build('style.winner', 'background-then-padding', 'reported', 'ViewModifier.chain', {
    declarations: [{ property: 'background', value: navy }, { property: 'padding', value: 10 }],
    scope: 'child', content: { width: 40, height: 24, color: rust }, origin: { x: 16, y: 16 },
  }, { origin: { x: 16, y: 16 }, content: { width: 40, height: 24, color: rust } }, {
    pixels: 'reported',
    note: 'SwiftUI wraps. AppKit apply-setter keeps the last property on one view and does not grow a wrapper.',
    referenceSamples: [sample(18, 18, background), sample(30, 30, rust)],
  }, 30),

  build('style.default', 'inherit', 'semantic', 'EnvironmentValues', {
    property: 'color', policy: 'inherit', inheritedValue: navy, initialValue: ink, rect: rect(16, 16, 48, 28),
  }, { initialValue: ink, rect: rect(16, 16, 48, 28) }, {
    pixels: 'geometry',
    samples: [sample(20, 20, navy)],
    inks: [{ color: navy, rect: rect(16, 16, 48, 28) }],
  }, 31),
  build('style.default', 'initial', 'semantic', 'EnvironmentValues', {
    property: 'color', policy: 'initial', inheritedValue: navy, initialValue: ink, rect: rect(16, 16, 48, 28),
  }, { initialValue: ink, rect: rect(16, 16, 48, 28) }, {
    pixels: 'geometry',
    samples: [sample(20, 20, ink)],
    inks: [{ color: ink, rect: rect(16, 16, 48, 28) }],
  }, 32),

  build('length.resolve', 'percent', 'unsupported', 'View.frame', {
    value: 50, unit: '%', reference: 'parent-content-width',
    parent: { x: 16, y: 16, width: 200, height: 40, color: paper }, child: { height: 16, color: navy },
  }, { parent: { x: 16, y: 16, width: 200, height: 40, color: paper }, child: { height: 16, color: navy } }, {
    pixels: 'unsupported',
    note: 'View.frame and NSLayoutConstraint.constant take points. A percent is not resolved through a multiplier.',
  }, 33),
  build('length.resolve', 'points', 'semantic', 'View.frame', {
    value: 50, unit: 'pt', reference: 'parent-content-width',
    parent: { x: 16, y: 16, width: 200, height: 40, color: paper }, child: { height: 16, color: navy },
  }, { parent: { x: 16, y: 16, width: 200, height: 40, color: paper }, child: { height: 16, color: navy } }, {
    pixels: 'geometry',
    formula: 'unit % resolves to value / 100 * parent.width; unit pt resolves to value',
    samples: [sample(20, 20, navy), sample(80, 20, paper)],
    inks: [{ color: navy, rect: rect(16, 16, 50, 16) }],
  }, 34),

  build('paint.order', 'front-on-top', 'semantic', 'View.zIndex', {
    children: ['back', 'front'], depth: { back: 0, front: 1 },
    paint: {
      back: { ...rect(20, 20, 70, 50), color: navy },
      front: { ...rect(50, 40, 70, 50), color: rust },
    },
  }, {
    back: { ...rect(20, 20, 70, 50), color: navy },
    front: { ...rect(50, 40, 70, 50), color: rust },
  }, {
    pixels: 'geometry',
    samples: [sample(30, 30, navy), sample(60, 50, rust), sample(100, 70, rust)],
  }, 35),
  build('paint.order', 'depth-swapped', 'semantic', 'View.zIndex', {
    children: ['back', 'front'], depth: { back: 1, front: 0 },
    paint: {
      back: { ...rect(20, 20, 70, 50), color: navy },
      front: { ...rect(50, 40, 70, 50), color: rust },
    },
  }, {
    back: { ...rect(20, 20, 70, 50), color: navy },
    front: { ...rect(50, 40, 70, 50), color: rust },
  }, {
    pixels: 'geometry',
    samples: [sample(30, 30, navy), sample(60, 50, navy), sample(100, 70, rust)],
  }, 36),
];

const meanings = [
  'flow.block', 'flow.inline', 'layout.axis', 'layout.grid', 'layout.overlay', 'text.run', 'image.fit',
  'control.edit', 'control.action', 'list.items', 'scroll.axis', 'navigation.destination', 'style.winner',
  'style.default', 'length.resolve', 'paint.order',
];
for (const meaning of meanings) {
  if (!cases.some((item) => item.meaning === meaning)) throw new Error('Missing meaning ' + meaning);
}
const unknown = registry.extract({ platform: sourcePlatform, operation: 'Canvas', location: { file, fixture: 'unsupported' } });
if (unknown.diagnostics[0]?.code !== 'unsupported-source-operation') throw new Error('Unsupported read was accepted');
const missingTarget = registry.lower({ meaning: 'flow.block', fields: {}, source: { platform: sourcePlatform, location: { file } }, diagnostics: [] }, 'no-such-platform');
if (missingTarget.diagnostics[0]?.code !== 'unsupported-target') throw new Error('Unsupported target was accepted');

const scaleControl = {
  meaning: 'layout.overlay',
  id: 'scale2',
  role: 'scale',
  basedOn: 'positive',
  viewport: { width: 390, height: 844 },
  scale: 2,
  expect: { pixels: 'scale', logical: { width: 390, height: 844 }, pixel: { width: 780, height: 1688 } },
};

function pinColumn(platform) {
  const path = new URL(`../../platform-style-rules/platforms/${platform}.json`, import.meta.url);
  const bytes = readFileSync(path);
  const json = JSON.parse(bytes.toString('utf8'));
  if (json.id !== platform) throw new Error(`Column id ${json.id} != ${platform}`);
  return {
    path: `experiments/platform-style-rules/platforms/${platform}.json`,
    sha256: createHash('sha256').update(bytes).digest('hex'),
    id: json.id,
    measurementPlan: json.measurementPlan,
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
  scale: 1,
  screenScaleNote: 'Host backingScaleFactor is recorded by the probe and is not the render scale. Logical viewports stay 390×844 and 1440×920.',
  background,
  font,
  asset,
  coordinate: {
    swiftui: 'top-left, y down',
    appkit: 'Root NSView.isFlipped is true, so frame origin is top-left and y increases downward. The unflipped-y and unflipped-document controls set isFlipped false and reuse the same y numbers.',
    scaling: 'Captured bitmaps use the case scale. Scale 1 maps one logical point to one pixel. The scale2 control uses scale 2 at 390×844 only.',
  },
  lengthFormula: 'View.frame and NSLayoutConstraint.constant accept points. Percent is extracted and left unresolved.',
  mismatch: 'max channel absolute difference > 20',
  nonblank: 'any channel < 250',
  region: { x: 0, y: 0, width: 360, height: 300 },
  plate: { x: 0, y: 0, width: 240, height: 160 },
  passes: ['a', 'b'],
  controls: { unknown, missingTarget },
  scaleControl,
  cases,
};

const destination = process.argv[2];
const assetDestination = process.argv[3];
if (!destination || !assetDestination) throw new Error('Usage: node plan.mjs OUT.json ASSET.png');
writeFileSync(assetDestination, png(asset.width, asset.height, assetPixels));
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} cases=${cases.length} meanings=${new Set(cases.map((item) => item.meaning)).size}`);
