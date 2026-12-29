import assert from "node:assert/strict";
import { join } from "node:path";
import test from "node:test";
import { repoRoot } from "./chrome-models.mjs";
import { metricTree, read, sizes } from "./metric-lengths/flutter.mts";
import { units } from "./metric-lengths/proof.mts";
import { withoutCell } from "./platform-proofs.mjs";
import { archive, findings, inputs, type Scores } from "./flutter-caret-proof/check.mts";
import { coverage } from "./flutter-caret-proof/corners.mts";
import { fields, treeOf } from "./flutter-caret-proof/fields.mts";
import { widgetLayer } from "./flutter-caret-proof/layers.mts";

const scores: Scores = read(join(archive, "scores.json"));
test("SDK omission has no author width and both real author widths remove to it", () => {
  const dir = join(archive, "sdk");
  assert.deepEqual(
    inputs(dir),
    read(join(repoRoot, "rules/controls/measured/flutter-caret.v1.json")).inputs,
  );
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const docs = fields(join(dir, w + "x" + h, String(z)), w, h);
      const widths = docs.map((doc) =>
        treeOf(doc)
          .children[0].style.filter((d) => d.property === "caretWidth")
          .map((d) => d.value.value),
      );
      assert.deepEqual(widths, [[], [6], [10]]);
    }
});
test("only both amounts in every measured context can publish", () => {
  assert.deepEqual(
    Object.keys(findings(scores)),
    units.map((u) => "style.caretWidth=length:" + u),
  );
  for (const edit of [
    (d: Scores) => d.pop(),
    (d: Scores) => d.splice(0, 1, d[1]),
    (d: Scores) => d[0].visible.fill(0),
    (d: Scores) => d[1].rows.pop(),
    (d: Scores) => d[2].rows[0].pop(),
    (d: Scores) => {
      d[3].rows[1][0].basis = 0;
    },
    (d: Scores) => {
      d[0].rows[0][0].value += 1;
    },
  ]) {
    const bad = structuredClone(scores);
    edit(bad);
    assert.throws(() => findings(bad));
  }
});
test("removing the top layer exposes the widget default, unlike a bare input", () => {
  const file = (name: string) => read(join(archive, "layer", name + ".json"));
  const defaults = file("defaults");
  const over = metricTree(file("20-block-over"));
  const omitted = metricTree(file("20-block-implicit"));
  assert.deepEqual(omitted, metricTree(file("20-block-under")));
  assert.deepEqual(
    withoutCell(widgetLayer(over, defaults), "style.caretLayer=above-text"),
    omitted,
  );
  assert.notDeepEqual(withoutCell(over, "style.caretLayer=above-text"), omitted);
  assert.deepEqual(widgetLayer(omitted, defaults), omitted);
  assert.throws(() => widgetLayer(over, []));
});
test("the circular coverage hypothesis cannot explain the reflected SDK samples", () => {
  assert.ok(Math.abs(coverage(1, 0, 0) - Math.PI / 4) < 0.0001);
  assert.equal(coverage(10, 0, 0), 0);
  assert.equal(coverage(10, 9, 9), 1);
  const rows = read(join(archive, "corners.json"));
  assert.equal(rows.length, 16);
  for (const r of rows) assert.ok(r.pixels > 0);
  assert.ok(
    rows.some(
      (r: { asymmetric: number; paintedRedError: number; areaRedError: number }) =>
        r.asymmetric > 0 && r.areaRedError > r.paintedRedError,
    ),
  );
});
