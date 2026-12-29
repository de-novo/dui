// Exercise XML conversion without asking the renderer or reading SDK output.
import assert from "node:assert/strict";
import { join } from "node:path";
import test from "node:test";
import { pathToFileURL } from "node:url";
import { repoRoot } from "../chrome-models.mjs";
import { cases, names } from "./controls.mts";
import type { Node } from "../metric-lengths/proof.mts";

const { androidLayout } = await import(
  pathToFileURL(join(repoRoot, "scripts/platforms/android.mjs")).href
);
function input(id: string, phase: "original" | "alternate" | "omitted" = "original") {
  const c = cases.find((c) => c.id === id);
  assert.ok(c);
  return names(c, phase).xml;
}
function views(xml: string): Node[] {
  return androidLayout("host", Buffer.from(xml), { direction: "ltr" });
}
function value(node: Node, property: string) {
  const found = node.style.filter((d) => d.property === property);
  assert.ok(found.length <= 1, property);
  return found[0]?.value.value;
}
test("unlinked children retain separate parent edges and missing targets stay unresolved", () => {
  const free = views(input("relative_toendof", "omitted"));
  assert.deepEqual(
    free.slice(1).map((n) => value(n, "edgeConstraint")),
    [
      '"left = parent.left + 36, top = parent.top + 26"',
      '"left = parent.left + 90, top = parent.top + 60"',
      '"left = parent.left, top = parent.top"',
    ],
  );
  const missing = views(input("relative_toendof").replace("@id/a", "@id/missing"));
  assert.ok(missing[3].unresolvedStyle?.length);
  assert.equal(value(missing[3], "edgeConstraint"), undefined);
});
test("overlaid children share a cell, centered margins supply only the remaining displacement", () => {
  const [parent, ...children] = views(input("stack_rtl", "omitted"));
  assert.equal(value(parent, "display"), "grid");
  for (const child of children)
    for (const p of ["gridRowStart", "gridColumnStart"]) assert.equal(value(child, p), 1);
  const [, child] = views(input("frame_margins"));
  assert.deepEqual(
    ["marginStart", "marginEnd", "marginTop", "marginBottom", "left", "top"].map((p) =>
      value(child, p),
    ),
    [8, 4, 6, 2, 2, 2],
  );
  const [, atEnd] = views(input("frame_margins", "alternate"));
  assert.equal(value(atEnd, "left"), undefined);
  assert.equal(value(atEnd, "top"), undefined);
});
test("padded parents honor an explicit opt-out and report an unresolved request", () => {
  for (const name of ["framelayout", "linearlayout", "relativelayout"]) {
    const src = input("clip_" + name);
    assert.equal(value(views(src)[0], "overflowClipBox"), "padding-box");
    assert.equal(
      value(views(input("clip_" + name, "omitted"))[0], "overflowClipBox"),
      "content-box",
    );
    const [unknown] = views(src.replace('"false"', '"@bool/unknown"'));
    assert.ok(unknown.unresolvedStyle?.length);
    assert.equal(value(unknown, "overflowClipBox"), undefined);
  }
});
test("the default row joins only images with explicit baselines", () => {
  const explicit = views(input("baseline_image"));
  const omitted = views(input("baseline_image", "omitted"));
  assert.equal(value(explicit[2], "alignSelf"), "baseline");
  assert.equal(value(omitted[2], "alignSelf"), undefined);
  assert.equal(value(explicit[2], "firstBaselineOffset"), 6);
});
