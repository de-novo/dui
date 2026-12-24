import test from 'node:test';
import assert from 'node:assert/strict';
import { keyframesOf, keyframesRule, timingOf } from './script-effects.mjs';

const fail = (message) => { throw new TypeError(message); };
const offsets = (input) => keyframesOf(input, fail).map(({ offset }) => offset);

// Web Animations 1 §5.3.4, "calculate the offset of each keyframe".
test('missing offsets stand at equal distances', () => {
  assert.deepEqual(offsets([{}, {}, {}, {}]), [0, 1 / 3, 2 / 3, 1]);
  assert.deepEqual(offsets([{ opacity: 0 }]), [1]);
  assert.deepEqual(offsets([{}, { offset: 0.8 }, {}]), [0, 0.8, 1]);
});

// The example of §6.5.2: lists of different length, one easing for all.
test('lists of values become one list of keyframes', () => {
  const frames = keyframesOf({ opacity: [0, 0.5, 1], left: ['0px', '10px'], easing: ['ease-in', 'ease-out'] }, fail);
  assert.deepEqual(frames.map(({ offset, easing, values }) => [offset, easing, values]), [
    [0, 'ease-in', [['opacity', 0], ['left', '0px']]],
    [0.5, 'ease-out', [['opacity', 0.5]]],
    [1, 'ease-in', [['opacity', 1], ['left', '10px']]],
  ]);
  assert.deepEqual(offsets({ opacity: [0, 1, 0], offset: [0, 0.2] }), [0, 0.2, 1]);
});

test('offsets out of order or range are errors', () => {
  for (const list of [[0.5, 0.2], [-1], [2], [Number.NaN]]) assert.throws(() => offsets(list.map((offset) => ({ offset }))), TypeError);
});

test('a rule keeps names, curves, compositions and jumps', () => {
  const frames = keyframesOf([
    { backgroundColor: '#f00', '--gap': '2px', 'not-idl': 1 },
    { offset: 0.5, transform: 'none', easing: 'steps(2)', composite: 'add' },
    { offset: 0.5, transform: 'scale(2)' },
    { opacity: '1}', width: 'url(a;b)' },
  ], fail);
  assert.equal(keyframesRule('k', frames), '@keyframes k{0%{background-color:#f00;--gap:2px;animation-timing-function:linear}'
    + '49.9999999%{transform:none;animation-timing-function:steps(2);animation-composition:add}'
    + '50%{transform:scale(2);animation-timing-function:linear}'
    + '100%{width:url(a;b);animation-timing-function:linear}}');
});

test('timing has the names of the model', () => {
  const { timing, easing, composition } = timingOf({ duration: 200, iterations: Infinity, direction: 'alternate-reverse', easing: 'ease' }, fail);
  assert.deepEqual([timing.durationMs, timing.iterations, timing.direction, timing.fill, easing, composition], [200, 'infinite', 'alternateReverse', 'none', 'ease', 'replace']);
  assert.throws(() => timingOf({ direction: 'sideways' }, fail), TypeError);
});
