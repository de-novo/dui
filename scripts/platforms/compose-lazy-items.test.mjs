import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const LAZY = "androidx.compose.foundation.lazy.";
const text = (words) => ({ type: "Text", arguments: { text: words } });
const items = (result, more = {}, type = `${LAZY}LazyDslKt.items`) => ({ type, arguments: { itemContent: { result }, ...more } });

/** What a lazy list or grid holds: a text by its words, a group as its layout and its content. */
function held(type, ...content) {
  const read = ({ tag, kind, parts, style = [], children = [] }) => {
    if (kind === "text") return parts[0].value;
    if (tag === "Text") return read(children[0]);
    return [style.find(({ property }) => property === "direction")?.value.value, ...children.map(read)];
  };
  const root = controlTree({ platform: "compose", type, children: content, location }, convertElement);
  return { shown: (root.children ?? []).map(read), open: [root, ...(root.children ?? [])].flatMap(({ unresolvedStyle = [] }) => unresolvedStyle.map(({ reason }) => reason)) };
}

test("the views that the code of the items returned stand in the list, in their order", () => {
  assert.deepEqual(held(`${LAZY}LazyDslKt.LazyColumn`, text("Head"), items([text("One"), [text("Two")]], { count: 2 }), text("Foot")), { shown: ["Head", "One", "Two", "Foot"], open: [] });
  assert.deepEqual(held(`${LAZY}LazyDslKt.LazyColumn`, { type: `${LAZY}LazyListScope.item`, arguments: { content: text("One"), key: "a", contentType: null } }), { shown: ["One"], open: [] });
});

test("an item without a view keeps its place, which has the space of an item or a cell of a grid", () => {
  assert.deepEqual(held(`${LAZY}LazyDslKt.LazyColumn`, items([null, text("Two")])), { shown: [["column"], "Two"], open: [] });
  assert.deepEqual(held(`${LAZY}grid.LazyGridDslKt.LazyVerticalGrid`, items([null, text("Two")], {}, `${LAZY}grid.LazyGridDslKt.items`)), { shown: [["overlay"], "Two"], open: [] });
});

test("the views of one item follow each other in a list and lie over each other in the grids", () => {
  const two = [[text("One"), text("Two")]];
  assert.deepEqual(held(`${LAZY}LazyDslKt.LazyColumn`, items(two)).shown, [["column", "One", "Two"]]);
  assert.deepEqual(held(`${LAZY}LazyDslKt.LazyRow`, items(two)).shown, [["row", "One", "Two"]]);
  assert.deepEqual(held(`${LAZY}grid.LazyGridDslKt.LazyVerticalGrid`, items(two, {}, `${LAZY}grid.LazyGridDslKt.items`)).shown, [["overlay", "One", "Two"]]);
  assert.deepEqual(held(`${LAZY}staggeredgrid.LazyStaggeredGridDslKt.LazyVerticalStaggeredGrid`, items(two, {}, `${LAZY}staggeredgrid.LazyStaggeredGridDslKt.items`)).shown, [["overlay", "One", "Two"]]);
});

test("without what the code returned the items stay open", () => {
  const { shown, open } = held(`${LAZY}LazyDslKt.LazyColumn`, { type: `${LAZY}LazyDslKt.itemsIndexed`, arguments: { items: ["a", "b"], itemContent: "code" } });
  assert.deepEqual([shown.length, open], [1, [`What the code of ${LAZY}LazyDslKt.itemsIndexed returns for its items is not known`]]);
});

test("an item goes over the lanes that its span names", () => {
  const span = { result: [null, { api: `${LAZY}grid.LazyGridSpanKt.GridItemSpan`, args: { currentLineSpan: { value: 2 } } }] };
  const root = controlTree({ platform: "compose", type: `${LAZY}grid.LazyGridDslKt.LazyVerticalGrid`, children: [items([text("One"), text("Two")], { span }, `${LAZY}grid.LazyGridDslKt.items`)], location }, convertElement);
  const spans = root.children.map(({ style = [] }) => style.filter(({ property }) => property.startsWith("grid")).map(({ property, value }) => [property, value.value]));
  assert.deepEqual(spans, [[], [["gridColumnSpan", 2]]]);
});
