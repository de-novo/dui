import assert from "node:assert/strict";
import { test } from "node:test";

import { withoutLimit } from "./tree.mts";

const word = (property, value) => ({ property, value: { kind: "keyword", value } });
const from = { text: "ScrollView" };
const shrinks = (style, children) => {
  withoutLimit(children, style, from);
  return children.map((child) => (child.style ?? []).filter(({ property }) => property === "shrink").map(({ value }) => value.value));
};

test("nothing gives way in a container that scrolls along its direction", () => {
  assert.deepEqual(shrinks([word("direction", "column"), word("overflowY", "scroll")], [{ kind: "element" }, { kind: "text" }]), [[0], []]);
  assert.deepEqual(shrinks([word("direction", "row-reverse"), word("overflowX", "auto")], [{ kind: "element", style: [] }]), [[0]]);
});

test("a container that scrolls across, clips or has no direction keeps its children as they are", () => {
  assert.deepEqual(shrinks([word("direction", "column"), word("overflowX", "scroll"), word("overflowY", "hidden")], [{ kind: "element" }]), [[]]);
  assert.deepEqual(shrinks([word("overflowY", "scroll")], [{ kind: "element" }]), [[]]);
});

test("a child with a share of its own keeps it", () => {
  const child = { kind: "element", style: [{ property: "shrink", value: { kind: "number", value: 1 } }] };
  assert.deepEqual(shrinks([word("direction", "column"), word("overflowY", "auto")], [child]), [[1]]);
});

test("an implicit shrink keeps its source and leaves a sibling's shared style untouched", () => {
  const style = [word("display", "flex")];
  const first = { kind: "element", style };
  const other = { kind: "element", style };
  withoutLimit([first], [word("direction", "row"), word("overflowX", "scroll")], from);
  assert.deepEqual(first.style, [...style, { property: "shrink", value: { kind: "number", value: 0 }, from }]);
  assert.deepEqual(other.style, [word("display", "flex")]);
});
