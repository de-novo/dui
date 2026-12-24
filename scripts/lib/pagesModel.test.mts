import assert from "node:assert/strict";
import { test } from "node:test";
import { pruneSourceModelDoc } from "./pagesModel.ts";

const screens = [
  { id: "home", component: "page", layoutChain: ["layout"] },
  { id: "login", component: "auth" },
];
const components = [
  { id: "page", root: { kind: "instance", id: "child", component: "button" } },
  { id: "button" },
  { id: "layout" },
  { id: "auth" },
];
const keep = new Set(["home"]);

test("display classes follow retained components, layouts and instances", () => {
  const displayClasses = { "*": [1], page: [2], layout: [3], button: [4], auth: [5], unknown: [6] };
  const styleEvidence = [{ screen: "home" }, { screen: "login" }, { screen: "unknown" }];
  const result = pruneSourceModelDoc(
    { screens, components, documentStyle: { displayClasses, styleEvidence } },
    keep,
  );
  assert.deepEqual(result.documentStyle, {
    displayClasses: { "*": [1], page: [2], layout: [3], button: [4], unknown: [6] },
    styleEvidence: [{ screen: "home" }, { screen: "unknown" }],
  });
  assert.deepEqual(displayClasses.auth, [5]);
});

test("pruning the only style owner omits the empty document style", () => {
  const result = pruneSourceModelDoc(
    { screens, components, documentStyle: { displayClasses: { auth: [1] } } },
    keep,
  );
  assert.equal("documentStyle" in result, false);
});
