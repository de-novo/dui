import assert from "node:assert/strict";
import test from "node:test";
import { flutterTypographyRules } from "./flutter-typography.mjs";
import { Missing } from "./missing-fact.mjs";

const rule = { locale: "locale", brightness: "brightness", gives: "style" };
/** The styles that a typography gives, by name, where only these facts are known around it. */
function styles(value, known = {}) {
  const around = (name, what) => {
    if (!Object.hasOwn(known, name)) throw new Missing(what);
    return known[name];
  };
  const like = (_input, style, { on }) => [on, style];
  return Object.fromEntries(flutterTypographyRules.typography({ rule, read: [{ value }], around, like }).gives);
}
const of2018 = { type: "Typography.material2018" };

test("the 2021 styles are the usual ones and the same in every script", () => {
  assert.equal(Object.keys(styles({})).length, 15);
  assert.deepEqual(styles({}).bodyMedium, styles({ type: "Typography.material2021" }).bodyMedium);
  assert.deepEqual(styles({}).displayLarge.fontSize, { value: 57, unit: "dp" });
  assert.deepEqual(styles({}).displayLarge.leadingDistribution, { value: "even" });
});

test("the older styles need the language of the app", () => {
  assert.throws(() => styles(of2018), Missing);
  const size = (locale) => styles(of2018, { locale }).titleLarge.fontSize.value;
  assert.deepEqual([size("en_US"), size("ko_KR"), size("ar")], [20, 21, 21]);
  assert.equal(styles(of2018, { locale: "zh-Hant-TW" }).titleMedium.fontSize.value, 17);
  assert.equal(styles(of2018, { locale: "ar" }).titleSmall.fontWeight.value, 500);
});

test("the app's own colors follow the brightness, its own geometry the script", () => {
  const value = { black: { bodySmall: { color: [1, 2, 3, 255] } }, white: { bodySmall: { color: [9, 9, 9, 255] } } };
  assert.throws(() => styles(value), Missing);
  assert.deepEqual(styles(value, { brightness: "Brightness.dark" }).bodySmall.color, { value: [9, 9, 9, 255] });
  assert.deepEqual(styles(value, { brightness: "Brightness.light" }).bodySmall.color, { value: [1, 2, 3, 255] });
  const dense = { dense: { bodySmall: { fontSize: 30 } } };
  assert.deepEqual(styles(dense, { locale: "ja" }).bodySmall.fontSize, { value: 30, unit: "dp" });
  assert.deepEqual(styles(dense, { locale: "en" }).bodySmall.fontSize, { value: 12, unit: "dp" });
});

test("a generation that Flutter does not have is not guessed", () => {
  assert.throws(() => styles({ type: "Typography.material2030" }), Missing);
});
