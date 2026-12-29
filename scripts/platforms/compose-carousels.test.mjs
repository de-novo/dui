import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const dp = (value) => ({ value, unit: "dp" });
const LETTERS = [..."ABCDEFGH"];
const carousel = (type, state, { laidOut = { width: 412 }, ...given }, calls) =>
  controlTree({ platform: "compose", type, laidOut, arguments: { state: { type: "rememberCarouselState", arguments: { itemCount: { result: 8 }, ...state }, ...(calls && { calls }) }, content: { result: LETTERS }, ...given }, location }, convertElement);
const styleOf = (node) => Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, value.value]));
const reasons = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);
const wordsIn = (node) => (node.kind === "text" ? node.parts[0].value : (node.children ?? []).map(wordsIn).join(""));
const shown = (node) => node.children.map((item) => [wordsIn(item), styleOf(item).width]);
const browse = { preferredItemWidth: dp(120), itemSpacing: dp(8) };

test("a carousel shows the items that fit, and the smaller ones first at its end", () => {
  const at = (initialItem) => shown(carousel("HorizontalMultiBrowseCarousel", { initialItem }, browse));
  assert.deepEqual(at(0), [["A", 120], ["B", 120], ["C", 92], ["D", 56]]);
  assert.deepEqual(at(2), [["C", 120], ["D", 120], ["E", 92], ["F", 56]]);
  assert.deepEqual(at(6), [["E", 56], ["F", 120], ["G", 120], ["H", 92]]);
  assert.deepEqual(at(7), [["E", 56], ["F", 92], ["G", 120], ["H", 120]]);
});

test("an item is as long as a large one inside its cut, and stands in the middle of it", () => {
  const [, , , small] = carousel("HorizontalMultiBrowseCarousel", {}, browse).children;
  assert.equal(styleOf(small).overflowX, "hidden");
  assert.equal(styleOf(small).justifyContent, "center");
  assert.equal(styleOf(small.children[0]).width, 120);
});

test("where the state stands now counts more than where it began", () => {
  const first = (...given) => shown(carousel("HorizontalMultiBrowseCarousel", ...given))[0][0];
  assert.equal(first({ initialItem: 1, currentItem: 3 }, browse), "D");
  assert.equal(first({ initialItem: 1 }, browse, [{ name: "scrollToItem", arguments: { item: 2 } }]), "C");
  assert.match(reasons(carousel("HorizontalMultiBrowseCarousel", { currentItemOffsetFraction: 0.25 }, browse))[0], /between two items/);
});

test("the items on show share the padding at an end", () => {
  const padded = (initialItem) => carousel("HorizontalMultiBrowseCarousel", { initialItem }, { ...browse, contentPadding: { type: "PaddingValues", arguments: { horizontal: dp(16) } } });
  assert.deepEqual([styleOf(padded(0)).paddingStart, shown(padded(0))], [16, [["A", 116], ["B", 116], ["C", 88], ["D", 52]]]);
  assert.deepEqual([styleOf(padded(1)).paddingStart, shown(padded(1))[0]], [0, ["B", 120]]);
  assert.deepEqual([styleOf(padded(7)).paddingEnd, shown(padded(7)).at(-1)], [16, ["H", 116]]);
});

test("without its width the carousel shows its items and says what is missing", () => {
  const open = carousel("HorizontalUncontainedCarousel", {}, { itemWidth: dp(150), laidOut: {} });
  assert.match(reasons(open)[0], /share its width, and the facts do not include it/);
  assert.equal(wordsIn(open), "ABCDEFGH");
  assert.match(reasons(carousel("HorizontalMultiBrowseCarousel", {}, { itemSpacing: dp(8) }))[0], /no known preferredItemWidth/);
});
