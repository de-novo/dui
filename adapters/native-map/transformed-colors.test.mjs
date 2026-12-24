import assert from "node:assert/strict";
import { test } from "node:test";
import { grayOf, transformedColorRules } from "./transformed-colors.mjs";

const rule = { color: "color", scheme: "scheme", gives: "text", colors: { light: [60, 60, 67, 153], dark: [235, 235, 245, 153] } };
const read = (value, color) =>
  transformedColorRules.transformedColor({ rule, read: [{ value }], near: () => color, take: () => {}, around: () => "dark", like: (path, given) => ({ path, value: given }) });

test("the gray of a color is that of UIKit", () => {
  // UIColor(red: 0.2, green: 0.4, blue: 0.8, alpha: 0.5), and each channel alone.
  assert.deepEqual(grayOf([51, 102, 204, 128]), [167, 167, 167, 128]);
  assert.deepEqual([[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]].map((color) => grayOf(color)[0]), [127, 220, 76]);
});

test("a transformer changes the color of its configuration", () => {
  assert.deepEqual(read(".grayscale", [51, 102, 204, 255]), { last: [{ path: "text", value: [167, 167, 167, 255] }] });
  assert.deepEqual(read(".monochromeTint"), { last: [{ path: "text", value: [235, 235, 245, 153] }] });
  assert.deepEqual(read([1, 2, 3, 255]), { last: [{ path: "text", value: [1, 2, 3, 255] }] });
  assert.deepEqual([read(".preferredTint"), read(null)], [{}, {}]);
});

test("a transformer that is not known, and a gray of no color, are reported", () => {
  assert.throws(() => read(".own"), /own/);
  assert.throws(() => read(".grayscale"), /no color of its own/);
});
