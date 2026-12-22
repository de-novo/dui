import assert from "node:assert/strict";
import test from "node:test";
import { expandedHeading } from "./lib/pagesHeading.ts";
import { viewportTimeoutMs } from "./lib/pagesModel.ts";

test("Pages scales only executed viewport commands and caps the total deadline", () => {
  assert.equal(viewportTimeoutMs(10, false), 300_000);
  assert.equal(viewportTimeoutMs(100, false), 300_000);
  assert.equal(viewportTimeoutMs(1, true), 300_000);
  assert.equal(viewportTimeoutMs(5, true), 450_000);
  assert.equal(viewportTimeoutMs(10, true), 900_000);
  assert.equal(viewportTimeoutMs(100, true), 900_000);
});

test("Pages reads each expanded product heading without counting links or unrelated components", () => {
  const element = (tag: string, value: string) => ({
    kind: "element",
    tag,
    children: [{ kind: "text", parts: [{ kind: "literal", value }] }],
  });
  const model = {
    screens: [
      { route: "/en", component: "tea" },
      { route: "/ko", component: "rice" },
    ],
    components: [
      {
        id: "rice",
        root: { kind: "element", children: [element("a", "Green tea"), element("h1", "이천 쌀")] },
      },
      { id: "tea", root: element("a", "이천 쌀") },
    ],
  };
  assert.equal(expandedHeading(model, "/ko"), "이천 쌀");
  assert.equal(expandedHeading(model, "/en"), undefined);
  model.components[1]!.root = element("h1", "Green tea");
  assert.equal(expandedHeading(model, "/en"), "Green tea");
});
