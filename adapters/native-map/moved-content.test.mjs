// Content that the state of its container moves or hides, and what stands behind it.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const tree = (platform, type, args) => controlTree({ platform, type, arguments: args, location }, () => ({ style: [], unresolvedStyle: [] }));
const open = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);
const styleOf = (node, name) => (node.style ?? []).find(({ property }) => property === name)?.value;

const swipe = (state, more) => tree("compose", "SwipeToDismissBox", { state: { type: "SwipeToDismissBoxState", arguments: state }, backgroundContent: "Delete", content: "Mail", ...more });

test("a row that can be swiped has what is behind it under it", () => {
  const [behind, row] = swipe({}).children;
  assert.equal(JSON.stringify(behind).includes("Delete"), true);
  assert.equal(JSON.stringify(row).includes("Mail"), true);
  assert.equal(styleOf(row, "left"), undefined);
});

test("a swiped row stands aside by its own width", () => {
  const left = (state, more) => styleOf(swipe(state, more).children.at(-1), "left")?.value;
  assert.equal(left({ currentValue: "SwipeToDismissBoxValue.StartToEnd" }), 100);
  assert.equal(left({ initialValue: "SwipeToDismissBoxValue.EndToStart" }), -100);
  assert.equal(left({ targetValue: "SwipeToDismissBoxValue.EndToStart", progress: 0.25 }), -25);
  assert.equal(styleOf(swipe({ currentValue: "StartToEnd" }, { layoutDirection: "LayoutDirection.Rtl" }).children.at(-1), "right").value, 100);
});

test("a swipe without its progress stays open", () => {
  assert.match(open(swipe({ targetValue: "SwipeToDismissBoxValue.EndToStart" }))[0], /backgroundContent/);
});

test("the disc of a pull stands where the pull has brought it", () => {
  const disc = (args) => tree("compose", "PullToRefreshDefaults.IndicatorBox", { content: "·", ...args });
  const down = (node) => styleOf(node, "transform").operations[0].translate.y.value;
  assert.equal(down(disc({ isRefreshing: true })), 40);
  assert.equal(styleOf(disc({ isRefreshing: true }), "clipShape"), undefined);
  const half = disc({ isRefreshing: false, state: { type: "PullToRefreshState", arguments: { distanceFraction: 0.25 } } });
  assert.equal(down(half), -20);
  assert.equal(styleOf(half, "clipShape").clips[0].shape.inset.top.value, 20);
  assert.equal(styleOf(half, "elevation").value, 3);
  assert.equal(styleOf(disc({ isRefreshing: false }), "elevation"), undefined);
  assert.equal(styleOf(disc({ isRefreshing: false }), "clipShape").clips[0].shape.inset.top.value, 40);
});

test("a pull that the look cannot draw is reported", () => {
  const state = { type: "PullToRefreshState", arguments: { distanceFraction: 0.5 } };
  assert.match(open(tree("compose", "PullToRefreshBox", { isRefreshing: false, content: "a", state }))[0], /distanceFraction/);
  assert.deepEqual(open(tree("compose", "PullToRefreshBox", { isRefreshing: true, content: "a" })), []);
});

// ModalBottomSheet opens itself, so only a sheet that has been hidden again is gone.
test("a modal sheet is gone when its state is hidden now, not when it starts hidden", () => {
  const sheet = (state) => tree("compose", "ModalBottomSheet", { content: "a", sheetState: { type: "SheetState", arguments: state } });
  assert.equal(styleOf(sheet({ initialValue: "SheetValue.Hidden" }), "display"), undefined);
  assert.equal(styleOf(sheet({ currentValue: "SheetValue.Hidden" }), "display").value, "none");
  assert.deepEqual(open(sheet({ currentValue: "SheetValue.Hidden" })), []);
});

test("a long previous title of an iOS bar gives way to Back", () => {
  const label = (previousPageTitle, more) => JSON.stringify(tree("flutter", "cupertino.CupertinoNavigationBar", { previousPageTitle, ...more }));
  assert.match(label("Twelve chars"), /Twelve chars/);
  assert.match(label("Thirteen char"), /"Back"/);
  assert.doesNotMatch(label("Thirteen char"), /Thirteen/);
  assert.match(JSON.stringify(tree("flutter", "cupertino.CupertinoNavigationBarBackButton", { previousPageTitle: "Thirteen char" })), /"Back"/);
});
