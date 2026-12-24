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

// ModalBottomSheet opens itself, so only a sheet that has been hidden again is gone.
test("a modal sheet is gone when its state is hidden now, not when it starts hidden", () => {
  const sheet = (state) => tree("compose", "ModalBottomSheet", { content: "a", sheetState: { type: "SheetState", arguments: state } });
  assert.equal(styleOf(sheet({ initialValue: "SheetValue.Hidden" }), "display"), undefined);
  assert.equal(styleOf(sheet({ currentValue: "SheetValue.Hidden" }), "display").value, "none");
  assert.deepEqual(open(sheet({ currentValue: "SheetValue.Hidden" })), []);
});
