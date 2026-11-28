// Image-orientation diagnosis. Frozen asset recipe matches the macOS matrix.
// The registry lower is the only source of plan.fields.fit.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { deflateSync, crc32 } from 'node:zlib';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const sourcePlatform = 'macos-swiftui';
const targetPlatform = 'appkit';
const file = 'experiments/style-wrapper-round2/macos-image-orientation/plan.mjs';
const registry = compile();

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];
const background = '#ffffff';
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
const assetBytes = png(asset.width, asset.height, assetPixels);

const matrixAsset = new URL('../macos/evidence/asset-marks.png', import.meta.url);
const matrixHash = createHash('sha256').update(readFileSync(matrixAsset)).digest('hex');
const assetHash = createHash('sha256').update(assetBytes).digest('hex');
if (assetHash !== matrixHash) {
  throw new Error(`asset ${assetHash} does not match the matrix asset ${matrixHash}`);
}

function rect(x, y, width, height) {
  return { x, y, width, height };
}

function sample(x, y, color) {
  return { x, y, color };
}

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

function build(id, fit, line) {
  const imageBox = rect(18, 16, 48, 32);
  const location = { file, line, fixture: `image.fit/${id}` };
  const operation = 'Image.resizable';
  const values = {
    asset: 'asset-marks.png',
    fit,
    intrinsicSize: { width: asset.width, height: asset.height },
    box: imageBox,
  };
  const fact = registry.extract({ platform: sourcePlatform, operation, values, location });
  if (fact.meaning !== 'image.fit') throw new Error(`${id}: meaning ${fact.meaning}`);
  const plan = registry.lower(fact, targetPlatform);
  if (plan.operation !== 'image-content-mode') throw new Error(`${id}: lowered ${plan.operation}`);
  if (plan.fields.fit !== fit) throw new Error(`${id}: plan.fields.fit ${plan.fields.fit}`);
  if (plan.platformFields && Object.keys(plan.platformFields).length) {
    throw new Error(`${id}: platform fields crossed the boundary`);
  }
  const row = rules.find((item) => item.id === 'image.fit');
  const sourceCell = row.platforms[sourcePlatform];
  const targetCell = row.platforms[targetPlatform];
  if (sourceCell.read !== operation) throw new Error(`${id}: read changed`);
  if (plan.operation !== targetCell.draw) throw new Error(`${id}: draw changed`);
  return {
    meaning: 'image.fit',
    id,
    role: 'semantic',
    sourceDeclaration: { platform: sourcePlatform, operation, values },
    consumed: Object.keys(fact.fields),
    dropped: fact.diagnostics.filter((item) => item.code === 'platform-specific-field').map((item) => item.field),
    fact,
    plan,
    column: {
      source: { read: sourceCell.read, draw: sourceCell.draw, loss: sourceCell.loss },
      target: { read: targetCell.read, draw: targetCell.draw, loss: targetCell.loss },
    },
    fixed: { box: imageBox, asset: 'asset-marks.png' },
    expect: {
      pixels: 'geometry',
      inks: [{ color: '#ff0000', rect: rect(imageBox.x, imageBox.y, 6, 6) }],
      samples: [
        sample(imageBox.x, imageBox.y, '#ff0000'),
        sample(imageBox.x + 1, imageBox.y + 1, '#ff0000'),
        sample(imageBox.x + 26, imageBox.y, '#0000ff'),
        sample(imageBox.x, imageBox.y + 18, '#00aa00'),
        sample(imageBox.x + 26, imageBox.y + 18, ink),
        sample(imageBox.x + 8, imageBox.y + 14, '#ff00ff'),
      ],
    },
  };
}

const cases = [
  build('none', 'none', 1),
  build('fill', 'fill', 2),
];

const document = {
  study: 'macos-image-orientation',
  question: 'Is the NSImageView red mark at y=34, against the SwiftUI oracle at y=16, caused by the offscreen CGContext traversal, the image representation, or plan.fields.fit?',
  registry: 'experiments/platform-style-rules/registry.mjs',
  columns: {
    'macos-swiftui': pinColumn('macos-swiftui'),
    appkit: pinColumn('appkit'),
  },
  sourcePlatform,
  targetPlatform,
  viewports,
  scale: 1,
  background,
  asset: { ...asset, sha256: assetHash, matrixSha256: matrixHash, orientationProperty: 'absent on the generated PNG' },
  marks: {
    red: { x: 0, y: 0, width: 6, height: 6, color: '#ff0000' },
    blue: { x: 26, y: 0, width: 6, height: 6, color: '#0000ff' },
    green: { x: 0, y: 18, width: 6, height: 6, color: '#00aa00' },
    ink: { x: 26, y: 18, width: 6, height: 6, color: ink },
    magenta: { x: 8, y: 14, width: 4, height: 4, color: '#ff00ff' },
  },
  coordinate: {
    swiftui: 'top-left, y down, sourceDeclaration.values only',
    appkitFrame: 'NSImageView frame comes from the dropped box, not from plan.fields',
    fit: 'NSImageView.imageScaling reads plan.fields.fit. none is scaleNone. fill is scaleAxesIndependently.',
  },
  mismatch: 'max channel absolute difference > 20',
  nonblank: 'any channel < 250',
  region: { x: 0, y: 0, width: 360, height: 300 },
  plate: { x: 0, y: 0, width: 240, height: 160 },
  box: { x: 18, y: 16, width: 48, height: 32 },
  passes: ['a', 'b'],
  cases,
};

const destination = process.argv[2];
const assetDestination = process.argv[3];
if (!destination || !assetDestination) throw new Error('Usage: node plan.mjs OUT.json ASSET.png');
writeFileSync(assetDestination, assetBytes);
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} asset=${assetHash} cases=${cases.length}`);
