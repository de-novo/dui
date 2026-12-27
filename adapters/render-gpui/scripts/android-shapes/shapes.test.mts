import assert from "node:assert/strict";
import test from "node:test";
import { variantReasons } from "./audit.mts";
import { cases, kinds, originals } from "./controls.mts";
import { documentOf, remove } from "./model.mts";
import { reference, reset } from "./resets.mts";
import { resetReasons } from "./findings.mts";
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
  assert.deepEqual(variantReasons(row, 36), []);
  for (const change of [
    { removed: 1 },
    { direct: 1 },
    { effect: 0 },
    { effect: 35 },
    { form: "length:cap" },
    { form: "length:cap", basis: -1 },
    { collision: true },
    { reasons: ["missing face"] },
  ])
    assert.ok(variantReasons({ ...row, ...change }, 36).length);
});

test("an auto reset keeps both explicit arms intact when removed", () => {
  for (const c of originals) {
    const doc = reference(c, 390, 844, 1, 2);
    for (const form of c.kind === "clip" ? ["inherit", "token"] : ["auto"]) {
      const { copy, off } = reset(doc, c, form, { width: 390, height: 844 });
      assert.notDeepEqual(copy, off);
      if (form === "auto") assert.deepEqual(off, doc);
    }
  }
});
test("an explicit regular pattern never proves a missing SDK dash", () => {
  const sample = {
    key: "390x844/1",
    property: "overflowClipRadius",
    name: "round_2_one_auto",
    form: "auto",
    strokeCase: false,
    issues: [],
    direct: 0,
    removed: 0,
    sourceError: 0,
    alternateError: 0,
    omissionError: 0,
    effect: 36,
    sdkEffect: 36,
    wrong: 36,
    baseChange: 72,
    vsOmitted: 0,
  };
  assert.deepEqual(resetReasons(sample), []);
  for (const change of [
    { strokeCase: true },
    { removed: 1 },
    { wrong: 0 },
    { effect: 0 },
    { sdkEffect: 35 },
    { issues: ["missing attribute"] },
  ])
    assert.ok(resetReasons({ ...sample, ...change }).length);
});
