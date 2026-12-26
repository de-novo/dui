import assert from "node:assert/strict";
import test from "node:test";
import { variantReasons } from "./audit.mts";
import { cases, kinds } from "./controls.mts";
import { documentOf, remove } from "./model.mts";
test("each independent deletion returns exactly to the omitted control tree", () => {
  for (const z of [1, 2])
    for (const kind of kinds) {
      const group = cases.filter((c) => c.kind === kind);
      const omitted = group.find((c) => c.phase === "omitted");
      assert.ok(omitted);
      const tree = documentOf(omitted, 390, 844, z).components[0].root;
      assert.equal(group.length, kind === "size" ? 5 : 4);
      for (const c of group.filter((c) => c.phase !== "omitted")) {
        const doc = documentOf(c, 390, 844, z);
        assert.notDeepEqual(doc.components[0].root, tree);
        assert.deepEqual(remove(doc, c.property).components[0].root, tree);
      }
    }
});

test("a bad deletion, hidden effect, diagnostic or shadowed default disqualifies a rewrite", () => {
  const row = {
    key: "390x844/1",
    name: "clip_one",
    property: "overflowClipRadius",
    form: "length:dp",
    direct: 0,
    removed: 0,
    effect: 36,
    reasons: [],
  };
  assert.deepEqual(variantReasons(row), []);
  for (const change of [
    { removed: 1 },
    { direct: 1 },
    { effect: 0 },
    { collision: true },
    { reasons: ["missing face"] },
  ])
    assert.ok(variantReasons({ ...row, ...change }).length);
});
