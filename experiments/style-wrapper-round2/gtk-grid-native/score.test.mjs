import assert from 'node:assert/strict';
import test from 'node:test';
import { allocationInk, compareRgba, decodePng, encodePng } from './score.mjs';
import { canonical, sha256Text } from './lower.mjs';

function solid(width, height, color, paint) {
  const rgba = Buffer.alloc(width * height * 4);
  for (let index = 0; index < width * height; index += 1) {
    rgba[index * 4] = color[0];
    rgba[index * 4 + 1] = color[1];
    rgba[index * 4 + 2] = color[2];
    rgba[index * 4 + 3] = 255;
  }
  paint?.(rgba, width, height);
  return { width, height, rgba };
}

test('png round trip and threshold counts', () => {
  const left = solid(2, 2, [231, 225, 214]);
  const right = solid(2, 2, [231, 225, 214], (rgba) => {
    rgba[0] = 146;
    rgba[1] = 28;
    rgba[2] = 54;
  });
  const decoded = decodePng(encodePng(2, 2, left.rgba));
  assert.deepEqual([...decoded.rgba], [...left.rgba]);
  const same = compareRgba(left, left);
  assert.equal(same.overThreshold, 0);
  assert.equal(same.sampleCount, 4);
  const diff = compareRgba(left, right);
  assert.equal(diff.overThreshold, 1);
  assert.equal(diff.maxChannel, 197);
  const quiet = solid(2, 2, [231, 225, 214], (rgba) => { rgba[0] = 240; });
  assert.equal(compareRgba(left, quiet).overThreshold, 0);
});

test('identical fixture hashes are not a comparison', () => {
  const body = canonical({ spans: { span: 2 } });
  assert.equal(sha256Text(body), sha256Text(body));
  const left = solid(2, 2, [0, 0, 0]);
  const right = solid(2, 2, [255, 0, 0]);
  assert.equal(compareRgba(left, right).overThreshold, 4);
});

test('allocation ink matches the painted rectangle only', () => {
  const frame = solid(4, 2, [231, 225, 214], (rgba, width) => {
    for (let y = 0; y < 1; y += 1) {
      for (let x = 0; x < 2; x += 1) {
        const index = (y * width + x) * 4;
        rgba[index] = 146;
        rgba[index + 1] = 28;
        rgba[index + 2] = 54;
      }
    }
  });
  frame.logicalWidth = 4;
  frame.logicalHeight = 2;
  const [row] = allocationInk(frame, [{
    id: 'span',
    color: '#921c36',
    allocation: { x: 0, y: 0, width: 2, height: 1 },
  }]);
  assert.equal(row.agrees, true);
  assert.equal(row.inside, 2);
  assert.equal(row.outsideMatch, 0);
  const missed = allocationInk(frame, [{
    id: 'span',
    color: '#921c36',
    allocation: { x: 2, y: 0, width: 2, height: 1 },
  }]);
  assert.equal(missed[0].agrees, false);
  assert.equal(missed[0].outsideMatch, 2);
});
