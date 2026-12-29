import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { convertCase } from "./surroundings-proofs.mjs";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const from = { syntax: "inline", text: "LazyColumn", location };
const LAZY = "androidx.compose.foundation.lazy.";
const LIST = [`${LAZY}LazyDslKt.LazyColumn`, `${LAZY}LazyDslKt.items`];
const STAGGERED = [`${LAZY}staggeredgrid.LazyStaggeredGridDslKt.LazyVerticalStaggeredGrid`, `${LAZY}staggeredgrid.LazyStaggeredGridDslKt.items`];
const PAGER = "androidx.compose.foundation.pager.PagerKt.HorizontalPager";
const text = (words) => ({ type: "Text", arguments: { text: words } });
const views = ["One", "Two", "Three"].map(text);
const valueIn = (style, property) => {
  const { value, unit } = style.find((one) => one.property === property)?.value ?? {};
  return unit ? `${value}${unit}` : value;
};
const reasons = (node) => [...(node.unresolvedStyle ?? []).map(({ reason }) => reason), ...(node.children ?? []).flatMap(reasons)];

/** Where a container starts: the words of each item and the place that says so. */
function starting([type, call], state, { value = {}, environment, result = views } = {}) {
  const children = call ? [{ type: call, arguments: { itemContent: { result } } }] : [];
  const root = controlTree({ platform: "compose", type, arguments: { state, ...(call ? {} : { pageContent: { result } }) }, children, environment, facts: [{ platform: "Compose", path: type, value, from }], location }, convertElement);
  const wordsOf = ({ kind, parts, children = [] }) => (kind === "text" ? parts[0].value : children.map(wordsOf).join(""));
  const places = (node, item) => [
    ...(valueIn(node.style ?? [], "initialScrollTarget") ? [[wordsOf(item), valueIn(node.style, "top") ?? "start", valueIn(node.style, "left")].filter(Boolean)] : []),
    ...(node.children ?? []).flatMap((child) => places(child, item)),
  ];
  const at = (property) => valueIn(root.style, property);
  return { items: root.children.map(wordsOf), at: root.children.flatMap((item) => places(item, item)), offset: at("initialScrollOffsetY"), padding: at("scrollPaddingTop"), open: reasons(root) };
}
const state = (name, given = {}, calls = []) => ({ type: name, arguments: given, calls });
const items = ["One", "Two", "Three"];

test("a list starts at the item that its state names", () => {
  const padded = { value: { "contentPadding.top": { value: 16, unit: "dp" } } };
  assert.deepEqual(starting(LIST, state("rememberLazyListState", { initialFirstVisibleItemIndex: 1 }), padded), { items, at: [["Two", "start"]], offset: undefined, padding: "16dp", open: [] });
  assert.deepEqual(starting(LIST, state("rememberLazyListState")), { items, at: [], offset: undefined, padding: undefined, open: [] });
});

test("the distance of a list counts in pixels of the screen", () => {
  const environment = { density: 2.5 };
  assert.deepEqual(starting(LIST, state("LazyListState", { firstVisibleItemScrollOffset: 50 }), { environment }).offset, "20px");
  assert.deepEqual(starting(LIST, state("LazyListState", { firstVisibleItemIndex: 1, firstVisibleItemScrollOffset: 50 }), { environment }).at, [["Two", "20px", "0px"]]);
  const { at, offset, open } = starting(LIST, state("LazyListState", { firstVisibleItemIndex: 1, firstVisibleItemScrollOffset: 50 }));
  assert.deepEqual([at, offset, open], [[], undefined, ["LazyListState counts in pixels of the screen, and the surroundings do not include its density"]]);
});

test("a call moves the list away from where it began, and to its last item at most", () => {
  const begun = { initialFirstVisibleItemIndex: 1, initialFirstVisibleItemScrollOffset: 7 };
  assert.deepEqual(starting(LIST, state("rememberLazyListState", begun, [{ name: "scrollToItem", arguments: { index: 2 } }])).at, [["Three", "start"]]);
  assert.deepEqual(starting(LIST, state("rememberLazyListState", begun, [{ name: "requestScrollToItem", arguments: { index: 9, scrollOffset: 30 } }]), { environment: { density: 1 } }).at, [["Three", "start"]]);
});

test("without the items before it the place is not known", () => {
  const { at, open } = starting(LIST, state("rememberLazyListState", { initialFirstVisibleItemIndex: 1 }), { result: null });
  assert.deepEqual([at, open], [[], [`What the code of ${LIST[1]} returns for its items is not known`]]);
  const strange = starting(LIST, state("rememberLazyListState", { initialFirstVisibleItemIndex: 1, other: 3 }));
  assert.deepEqual([strange.at, strange.open], [[], ["The argument other of rememberLazyListState is not converted"]]);
});

test("a staggered grid fills its lanes from the item it begins with", () => {
  assert.deepEqual(starting(STAGGERED, state("rememberLazyStaggeredGridState", { initialFirstVisibleItemIndex: 1 })).items, ["Two", "Three"]);
  const moved = starting(STAGGERED, state("rememberLazyStaggeredGridState", {}, [{ name: "scrollToItem", arguments: { index: 1 } }]));
  assert.deepEqual([moved.at, moved.open], [[], ["The grid keeps the lanes of the items it has shown, and the facts do not include them"]]);
});

test("a pager starts at a page and a share of it", () => {
  assert.deepEqual(starting([PAGER], state("rememberPagerState", { initialPage: 1, pageCount: { result: 2 } })), { items: ["One", "Two"], at: [["Two", "start"]], offset: undefined, padding: undefined, open: [] });
  assert.deepEqual(starting([PAGER], state("PagerState", { currentPage: 1, currentPageOffsetFraction: 0.25 })).at, [["Two", "0px", "25percent"]]);
  assert.deepEqual(starting([PAGER], state("rememberPagerState"), { result: null }).open, [`What the code in pageContent of ${PAGER} returns is not known`]);
});

test("the content of a scrolled view of Compose moves by its position", () => {
  const FOUNDATION = "androidx.compose.foundation.";
  const LOCALS = "androidx.compose.ui.platform.CompositionLocalsKt.";
  const moved = (axis, around, offset = 150) => {
    const [{ style = [], open = [] }] = convertCase({ platform: "Compose", facts: [[`${FOUNDATION}ScrollKt.${axis}Scroll`, {}], [`${FOUNDATION}ScrollState.scrollTo`, offset]], around });
    return [style.find(([property]) => property.startsWith("initialScroll")), open];
  };
  const density = [`${LOCALS}LocalDensity`, 2.5];
  assert.deepEqual(moved("vertical", [density]), [["initialScrollOffsetY", { kind: "length", value: 60, unit: "dp" }], []]);
  assert.deepEqual(moved("horizontal", [density, [`${LOCALS}LocalLayoutDirection`, "ltr"]])[0], ["initialScrollOffsetX", { kind: "length", value: 60, unit: "dp" }]);
  assert.deepEqual(moved("vertical", [], 0), [undefined, []]);
  assert.match(moved("vertical", [])[1][0], /LocalDensity/);
  assert.match(moved("horizontal", [density, [`${LOCALS}LocalLayoutDirection`, "rtl"]])[1][0], /begins at the right/);
});
