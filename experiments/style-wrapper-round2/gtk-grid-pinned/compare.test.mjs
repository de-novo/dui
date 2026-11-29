import assert from 'node:assert/strict';
import test from 'node:test';
import { diffBox, expectTexture } from './compare.mjs';

function solid(width, height, rgba) {
  const data = Buffer.alloc(width * height * 4);
  for (let index = 0; index < data.length; index += 4) {
    data[index] = rgba[0];
    data[index + 1] = rgba[1];
    data[index + 2] = rgba[2];
    data[index + 3] = 255;
  }
  return { width, height, rgba: data };
}

test('identical frames have an empty changed region', () => {
  const frame = solid(4, 3, [10, 20, 30]);
  const diff = diffBox(frame, solid(4, 3, [10, 20, 30]));
  assert.equal(diff.ok, true);
  assert.equal(diff.overThreshold, 0);
  assert.equal(diff.box, null);
  assert.equal(diff.nonzero, false);
});

test('one pixel is a nonzero falsifier at its own coordinate', () => {
  const left = solid(4, 3, [0, 0, 0]);
  const right = solid(4, 3, [0, 0, 0]);
  const index = (1 * 4 + 2) * 4;
  right.rgba[index] = 255;
  const diff = diffBox(left, right);
  assert.equal(diff.overThreshold, 1);
  assert.equal(diff.nonzero, true);
  assert.deepEqual(diff.box, { x: 2, y: 1, width: 1, height: 1 });
});

test('texture size is logical size times scale', () => {
  assert.equal(expectTexture({ width: 780, height: 1688 }, 390, 844, 2), true);
  assert.equal(expectTexture({ width: 390, height: 844 }, 390, 844, 2), false);
});
