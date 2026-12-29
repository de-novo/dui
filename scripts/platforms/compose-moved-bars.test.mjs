import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const from = { syntax: "inline", text: "bar", location };
const environment = { density: 2 };
const title = { type: "Text", arguments: { text: "Page" } };
const said = ({ value, unit, operations }) => (unit ? `${value}${unit}` : (operations ?? value));

/** What a bar shows with its state: the variant, the numbers, the style and what is open. */
function bar(type, state, { given = {}, behavior = {}, surroundings = environment, facts = [] } = {}) {
  const scrollBehavior = { type: "enterAlwaysScrollBehavior", arguments: { state, ...behavior } };
  const node = controlTree({ platform: "compose", type, arguments: { ...given, ...(state !== undefined && { scrollBehavior }) }, environment: surroundings, facts, location }, convertElement);
  const { variant, numbers } = node.control;
  const style = Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, said(value)]));
  return { variant, numbers, style, open: (node.unresolvedStyle ?? []).map(({ reason }) => reason) };
}
const topState = (given) => ({ type: "rememberTopAppBarState", arguments: given });
const under = { scrolled: 1 };

test("a top bar gets the scrolled color when the page lies under it", () => {
  assert.deepEqual(bar("TopAppBar", topState({ contentOffset: -100 }), { given: { title } }), { variant: undefined, numbers: under, style: {}, open: [] });
  // A hundredth of 64 dp is 1.28 pixels here.
  assert.equal(bar("TopAppBar", topState({ contentOffset: -1 })).numbers, undefined);
  assert.deepEqual(bar("TopAppBar", topState({ contentOffset: -100 }), { surroundings: {} }).open, ["The bar TopAppBar counts in pixels of the screen, and the surroundings do not include its density"]);
});

test("a top bar that moves with the page gets lower", () => {
  const moved = bar("CenterAlignedTopAppBar", topState({ initialHeightOffset: -28, contentOffset: -28 }));
  assert.deepEqual(moved, { variant: "centered", numbers: under, style: { height: "50px", minHeight: "0px", overflowX: "hidden", overflowY: "hidden" }, open: [] });
  assert.equal(bar("TopAppBar", topState({ heightOffset: -20 }), { given: { expandedHeight: { value: 40, unit: "dp" } } }).style.height, "30px");
  assert.equal(bar("TopAppBar", topState({ heightOffset: -400 })).style.height, "0px");
});

test("a bar with two rows that has lost the second one is the bar with one row", () => {
  const one = { variant: undefined, numbers: under, style: {}, open: [] };
  assert.deepEqual(bar("LargeTopAppBar", topState({ heightOffset: -176 }), { given: { title } }), one);
  assert.deepEqual(bar("LargeTopAppBar", topState({ heightOffset: -300, heightOffsetLimit: -300 }), { surroundings: {} }), one);
  assert.deepEqual(bar("MediumTopAppBar", { type: "TopAppBarState", arguments: { collapsedFraction: 1 } }), one);
  assert.equal(bar("LargeTopAppBar", topState({ contentOffset: 0 })).variant, "large");
  assert.deepEqual(bar("LargeTopAppBar", topState({ heightOffset: -88 })).open, ["The bar LargeTopAppBar is between its two heights, where it does not stay"]);
  assert.deepEqual(bar("LargeTopAppBar", topState({ heightOffset: -88 }), { surroundings: {} }).open, ["The bar LargeTopAppBar counts in pixels of the screen, and the surroundings do not include its density"]);
});

test("a bar at the bottom keeps its size and takes less room", () => {
  const state = (heightOffset) => ({ type: "rememberBottomAppBarState", arguments: { heightOffset, contentOffset: -900 } });
  assert.deepEqual(bar("BottomAppBar", state(-100)), { variant: undefined, numbers: undefined, style: { marginBottom: "-50px" }, open: [] });
  assert.equal(bar("FlexibleBottomAppBar", state(-900)).style.marginBottom, "-64px");
  assert.deepEqual(bar("BottomAppBar", state(0), { surroundings: {} }).style, {});
  assert.equal(bar("BottomAppBar", state(-100), { surroundings: {} }).open.length, 1);
});

test("a floating toolbar slides to its side together with the offset of the app", () => {
  const state = { type: "rememberFloatingToolbarState", arguments: { initialOffset: -40 } };
  const slid = (side, surroundings = environment, facts = []) => bar("HorizontalFloatingToolbar", state, { given: { expanded: true }, behavior: { exitDirection: `FloatingToolbarExitDirection.${side}` }, surroundings, facts });
  const move = (x, y, unit = "px") => ({ translate: { x: { value: x, unit }, y: { value: y, unit } } });
  assert.deepEqual(slid("Bottom").style.transform, [move(0, 20)]);
  assert.deepEqual(slid("Start", { density: 2, layoutDirection: "ltr" }).style.transform, [move(-20, 0)]);
  assert.deepEqual(slid("Start", { density: 2, layoutDirection: "rtl" }).style.transform, [move(20, 0)]);
  const offset = { platform: "Compose", path: "androidx.compose.foundation.layout.OffsetKt.offset", value: { y: { value: -16, unit: "dp" } }, from };
  assert.deepEqual(slid("Bottom", environment, [offset]).style.transform, [move(0, 20), move(0, -16, "dp")]);
  assert.match(slid("End").open[0], /needs the layout direction/);
});

test("a behavior without a known position changes nothing silently", () => {
  assert.deepEqual(bar("TopAppBar", "appState.bar").open, ["The state of the scroll behavior of TopAppBar is not known"]);
  assert.deepEqual(bar("TopAppBar", topState({ speed: 3 })).open, ["The argument speed of rememberTopAppBarState is not converted"]);
  assert.deepEqual(bar("TopAppBar", undefined).open, []);
});

test("a bar takes the height and the place of the title that the app gives", () => {
  const dp = (value) => ({ value, unit: "dp" });
  const middle = "Alignment.CenterHorizontally";
  assert.deepEqual(bar("TopAppBar", undefined, { given: { expandedHeight: dp(48), titleHorizontalAlignment: middle } }), { variant: "centered", numbers: undefined, style: { height: "48px", minHeight: "0px" }, open: [] });
  assert.deepEqual(bar("LargeFlexibleTopAppBar", undefined, { given: { expandedHeight: dp(200), titleHorizontalAlignment: middle } }), { variant: "large-flexible", numbers: { centered: 1 }, style: { height: "200px", minHeight: "0px" }, open: [] });
  // The second row is what the first one leaves, so another first row needs both heights.
  assert.deepEqual(bar("LargeTopAppBar", topState({ collapsedFraction: 1 }), { given: { collapsedHeight: dp(56) } }), { variant: undefined, numbers: under, style: { height: "56px", minHeight: "0px" }, open: [] });
  assert.deepEqual(bar("LargeTopAppBar", undefined, { given: { collapsedHeight: dp(56) } }).open, ["The argument collapsedHeight of LargeTopAppBar is not a known part of the control"]);
  assert.deepEqual(bar("TopAppBar", undefined, { given: { titleHorizontalAlignment: "Alignment.End" } }).open, ["The argument titleHorizontalAlignment of TopAppBar is not a known part of the control"]);
});

test("a bottom bar moves by the share of its way and no further than its limit", () => {
  const moved = (state, surroundings) => bar("BottomAppBar", { type: "BottomAppBarState", arguments: state }, { surroundings }).style.marginBottom;
  assert.equal(moved({ collapsedFraction: 0.5 }, {}), "-40px");
  assert.equal(moved({ heightOffset: -120, heightOffsetLimit: -100 }), "-50px");
});

test("a bar with a search bar goes up out of its room", () => {
  const field = { type: "SearchBarDefaults.InputField", arguments: { query: "tea" } };
  const bar = (type, given, { surroundings = environment, own } = {}) => {
    const state = { type: "rememberSearchBarScrollState", arguments: given };
    const scrollBehavior = { type: "SearchBarDefaults.enterAlwaysSearchBarScrollBehavior", arguments: own ?? { scrollState: state, canScroll: true } };
    return controlTree({ platform: "compose", type, arguments: { inputField: field, scrollBehavior }, environment: surroundings, location }, convertElement);
  };
  const styleOf = (node) => Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, value]));
  const shown = (node) => [node, node.children[0]].map(({ control }) => [control.kind, control.numbers?.scrolled]);
  const under = bar("AppBarWithSearch", { initialContentOffset: -100 });
  assert.deepEqual(shown(under), [["navigation-bar", 1], ["search-field", 1]]);
  assert.equal(under.style, undefined);
  assert.equal(under.unresolvedStyle, undefined);
  // The old bar has no scrolled colors.
  assert.deepEqual(shown(bar("TopSearchBar", { contentOffset: -100 })), [["navigation-bar", undefined], ["search-field", undefined]]);
  const { marginTop, clipShape } = styleOf(bar("AppBarWithSearch", { scrollOffset: -31.4, contentOffset: -31.4 }));
  assert.equal(marginTop.value, -15.5);
  assert.equal(clipShape.clips[0].shape.inset.top.value, 15.5);
  assert.equal(styleOf(bar("TopSearchBar", { scrollOffset: -400, scrollOffsetLimit: -128 })).marginTop.value, -64);
  const itself = bar("TopSearchBar", {}, { own: { initialOffset: -20, initialContentOffset: -20, canScroll: true } });
  assert.deepEqual([styleOf(itself).marginTop.value, itself.unresolvedStyle], [-10, undefined]);
  assert.match(bar("AppBarWithSearch", { contentOffset: -9 }, { surroundings: {} }).unresolvedStyle[0].reason, /do not include its density/);
});

test("the search bar in a bar is as wide as the app makes its field", () => {
  const facts = [{ platform: "Compose", path: "androidx.compose.foundation.layout.SizeKt.width", value: 500, unit: "dp", from }];
  const node = (type) => controlTree({ platform: "compose", type, arguments: { inputField: { type: "SearchBarDefaults.InputField", facts, arguments: {} } }, location }, convertElement);
  const widthOf = ({ style }) => style.findLast(({ property }) => property === "width").value;
  assert.equal(widthOf(node("SearchBar")).value, 500);
  assert.equal(widthOf(node("AppBarWithSearch").children[0]).value, 500);
});
