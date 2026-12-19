import test from 'node:test';
import assert from 'node:assert/strict';
import { parseUrangeList, urangeItemRange } from './font-urange.mjs';

// Valid inputs with their exact ranges, covering every production form of the CSS Syntax
// Level 3 <urange> type: the u '+' ident wildcard forms, the u dimension forms where the
// range end tokenizes with a unit, the u number forms including the u number number form
// that arises for U+2013-2014, case-insensitive hex, and wildcard padding.
const validItems = [
  ['U+2013-2014', [0x2013, 0x2014]],
  ['U+20-7e', [0x20, 0x7e]],
  ['u+1e00-1eff', [0x1e00, 0x1eff]],
  ['U+4??', [0x400, 0x4ff]],
  ['U+0-10FFFF', [0, 0x10ffff]],
  ['U+0025-00FF', [0x25, 0xff]],
  ['U+416', [0x416, 0x416]],
  ['U+A5', [0xa5, 0xa5]],
  ['U+26', [0x26, 0x26]],
  ['U+590-5ff', [0x590, 0x5ff]],
  ['U+4E00-9FFF', [0x4e00, 0x9fff]],
  ['U+30??', [0x3000, 0x30ff]],
  ['U+FF00-FF9F', [0xff00, 0xff9f]],
  ['U+abcd', [0xabcd, 0xabcd]],
  ['U+10FFFF', [0x10ffff, 0x10ffff]],
  ['U+1e5f', [0x1e5f, 0x1e5f]],
  ['U+4e00-4e05', [0x4e00, 0x4e05]],
  ['u+4??', [0x400, 0x4ff]],
  ['U+4?', [0x40, 0x4f]],
  ['U+???', [0, 0xfff]],
  ['U+0???', [0, 0xfff]],
  ['U+?????', [0, 0xfffff]],
  ['U+ff-FF', [0xff, 0xff]],
  ['U+00-10ffff', [0, 0x10ffff]],
  ['U+12345', [0x12345, 0x12345]],
];

test('every valid production form produces the spec range', () => {
  for (const [input, expected] of validItems) {
    assert.deepEqual(urangeItemRange(input), expected, input);
  }
});

test('wildcard ranges beyond U+10FFFF are invalid even within six positions', () => {
  assert.equal(urangeItemRange('U+abcde?'), null);
  assert.equal(urangeItemRange('U+??????'), null);
  assert.equal(urangeItemRange('U+1?????'), null);
  assert.equal(urangeItemRange('U+4?????'), null);
});

test('codepoints above U+10FFFF are invalid', () => {
  assert.equal(urangeItemRange('U+110000'), null);
  assert.equal(urangeItemRange('U+123456'), null);
  assert.equal(urangeItemRange('U+110000-120000'), null);
});

test('a start above the end is invalid', () => {
  assert.equal(urangeItemRange('U+30-20'), null);
  assert.equal(urangeItemRange('U+10FFFF-0'), null);
});

test('more than six digits or positions are invalid', () => {
  assert.equal(urangeItemRange('U+1234567'), null);
  assert.equal(urangeItemRange('U+4??????'), null);
  assert.equal(urangeItemRange('U+abcde??'), null);
  assert.equal(urangeItemRange('U+0-1234567'), null);
});

test('structurally malformed items are invalid', () => {
  for (const input of [
    'U+', 'U', 'U+G', 'U+1-', 'U+1-G', 'U+?4', 'U+4?5', 'U+4??-500', 'U+-123',
    'U+1e+5', 'U+ 123', 'U+20 -7e', 'V+20', '+20', '20', 'U+20-', 'u+', 'U++20',
  ]) {
    assert.equal(urangeItemRange(input), null, input);
  }
});

test('comma-separated lists parse every item and serialize', () => {
  const parsed = parseUrangeList('U+20-7e,U+a1-a6,U+a8,U+2013-2014,U+2018-201a');
  assert.deepEqual(parsed.ranges, [
    [0x20, 0x7e], [0xa1, 0xa6], [0xa8, 0xa8], [0x2013, 0x2014], [0x2018, 0x201a],
  ]);
  assert.equal(parsed.serialized, 'U+20-7e, U+a1-a6, U+a8, U+2013-2014, U+2018-201a');
});

test('CSS whitespace around items and commas is allowed', () => {
  const parsed = parseUrangeList('  U+20-7e ,\tU+4??\n');
  assert.deepEqual(parsed.ranges, [[0x20, 0x7e], [0x400, 0x4ff]]);
});

test('empty items, trailing commas, and empty input are invalid', () => {
  assert.equal(parseUrangeList(''), null);
  assert.equal(parseUrangeList('U+20,'), null);
  assert.equal(parseUrangeList('U+20,,U+30'), null);
  assert.equal(parseUrangeList(',U+30'), null);
});

test('one invalid item invalidates the whole list', () => {
  assert.equal(parseUrangeList('U+20-7e,U+110000'), null);
  assert.equal(parseUrangeList('U+30-20,U+20-7e'), null);
});
