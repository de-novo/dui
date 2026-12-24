import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mjs";
import { restingItems } from "../../adapters/native-map/keylines.mjs";
import { convertElement } from "./convert.mjs";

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

test("a centered carousel has a small item on each side, as the host measured at its start", () => {
  const at = (current) => restingItems("centered", { room: 360, gap: 8, least: 40, most: 56, count: 5, current });
  // carousel.centered-hero-compose-360 of the Compose host.
  assert.deepEqual([at(0).first, at(0).lengths], [0, [264, 40, 40]]);
  assert.deepEqual([at(2).first, at(2).lengths], [1, [40, 264, 40]]);
  assert.deepEqual([at(4).first, at(4).lengths], [2, [40, 40, 264]]);
});

test("a carousel with fewer items than places leaves the last ones empty", () => {
  const { first, lengths } = restingItems("browsed", { room: 412, gap: 8, wish: 200, least: 40, most: 56, count: 2, current: 0 });
  // Two large places and a medium one: (412 - 2 * 8) / 2.5 = 158.4, and a tenth of the medium 79.2 goes to the two.
  assert.deepEqual([first, lengths], [0, [162.36, 162.36]]);
});

test("the items lie where the Compose host has them", () => {
  const { cases } = JSON.parse(readFileSync(new URL("../../rules/controls/measured/compose.v1.json", import.meta.url), "utf8"));
  const resting = Object.entries(cases).filter(([, { numbers }]) => numbers?.resting === 1);
  assert.equal(resting.length, 7);
  for (const [name, { parts, given }] of resting) {
    const [, form, wish = 150, current] = /-(browsed|uncontained)-(?:(\d+)-)?(\d+)$/.exec(name);
    const { first, lengths, isAtEnd } = restingItems(form, { room: given.width, gap: 8, wish: Number(wish), least: 40, most: 56, count: 8, current: Number(current) });
    const total = lengths.reduce((sum, length) => sum + length + 8, -8);
    // At the end the last item is whole, and the first one goes over the edge.
    let at = isAtEnd ? given.width - total : 0;
    lengths.forEach((length, index) => {
      const { x, width } = parts.frames[`item${first + index}`];
      // The pager of the host counts in whole pixels: up to half a one is lost with each item.
      assert.ok(Math.abs(x + width / 2 - (at + length / 2)) <= 0.5 * (index + 1), `${name} item ${first + index}`);
      at += length + 8;
    });
  }
});
