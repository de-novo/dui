import assert from "node:assert/strict";
import test from "node:test";
import { measureLoad, verifyLoad } from "./viewer-load.mts";

function fixture() {
  const id = "view-0.html#document";
  const children = ["0", "1"].map((value) => ({
    kind: "element",
    id: "row-" + value,
    tag: "li",
    props: { "data-key": { kind: "literal", value } },
  }));
  return {
    screens: [{ route: "/view-0.html", component: id, name: "Records 0 run 17" }],
    components: [{ id, root: { kind: "element", id: "root", tag: "html", children } }],
  };
}

test("an intact load fixture requires a fresh title and its actual document", () => {
  verifyLoad(fixture(), 1, 2, 17);
  assert.throws(() => verifyLoad(fixture(), 1, 2, 18));
  assert.throws(() => verifyLoad(fixture(), 2, 2, 17));
  const stale = fixture();
  stale.screens[0].component = "view-1.html#document";
  assert.throws(() => verifyLoad(stale, 1, 2, 17));
  const duplicate = fixture();
  duplicate.components.push(duplicate.components[0]);
  assert.throws(() => verifyLoad(duplicate, 1, 2, 17));
});

test("total counts cannot hide a missing, duplicated or reordered item", () => {
  assert.throws(() => verifyLoad(fixture(), 1, 3, 17));
  const model = fixture();
  const children = model.components[0].root.children;
  children.reverse();
  assert.throws(() => verifyLoad(model, 1, 2, 17));
  children.reverse();
  children[1].id = children[0].id;
  assert.throws(() => verifyLoad(model, 1, 2, 17));
});

test("the load runner checks binary identity and repeat bounds before launching", async () => {
  await assert.rejects(measureLoad(import.meta.filename, "0".repeat(64), 1), /CLI differs/);
  for (const n of [0, 1.5, 1001])
    await assert.rejects(measureLoad(import.meta.filename, "", n), assert.AssertionError);
});
