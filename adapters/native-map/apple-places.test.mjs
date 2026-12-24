import assert from "node:assert/strict";
import { test } from "node:test";
import { applePlaceRules } from "./apple-places.mjs";

const like = (path, value) => ({ path, value });
const around = (fact, meaning) => {
  if (fact !== "scheme") throw new Error(meaning);
  return "dark";
};

test("a label that is off takes the color of its appearance", () => {
  const rule = { scheme: "scheme", gives: "text", colors: { light: [0, 0, 0, 66], dark: [255, 255, 255, 64] } };
  const read = (value) => applePlaceRules.disabledText({ rule, read: [{ value }], like, around });
  assert.deepEqual(read(false), { last: [{ path: "text", value: [255, 255, 255, 64] }] });
  assert.deepEqual(read(true), {});
});

test("a marked label without a color for that keeps its own", () => {
  const rule = { color: "highlightedTextColor", gives: "text" };
  const read = (value, color) => applePlaceRules.highlightedText({ rule, read: [{ value }], near: () => color, like });
  assert.deepEqual(read(true, [1, 2, 3, 255]), { last: [{ path: "text", value: [1, 2, 3, 255] }] });
  assert.deepEqual(read(true, undefined), {});
  assert.deepEqual(read(false, [1, 2, 3, 255]), {});
});

test("the shadow of a view goes up by its height, and has the usual color", () => {
  const rule = { usual: [0, 0, 0, 85], gives: "shadow" };
  const read = (value) => applePlaceRules.viewShadow({ rule, read: [{ value }], like });
  const { value } = read({ shadowBlurRadius: 6, shadowOffset: { width: 2, height: -3 } }).gives[0];
  assert.deepEqual(value.color, { value: [0, 0, 0, 85] });
  assert.deepEqual([value.radius.value, value.x.value, value.y.value], [6, 2, 3]);
  assert.deepEqual(read(null), {});
});

test("a style of a bar button that is not known is reported", () => {
  const rule = { weights: { plain: "medium" }, size: 17, gives: "font" };
  assert.throws(() => applePlaceRules.barButtonFont({ rule, read: [{ value: "loud" }], like }), /loud/);
});
