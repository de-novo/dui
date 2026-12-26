// An opt-in inventory of the starting controls. An earlier equivalent
// length cannot supply the missing changed or omitted SDK observations.
import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { popovers } from "../../../scripts/platforms/value-cases/popovers.mjs";
import { stacks } from "../../../scripts/platforms/value-cases/stacks.mjs";
import { texts } from "../../../scripts/platforms/value-cases/texts.mjs";

const read = (file: string) => fs.readFileSync(new URL(file, import.meta.url), "utf8");
const saved = JSON.parse(read("../../../rules/controls/measured/iphone-values.v1.json")).cases;
const sizes = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
function groups(rows: string[][], cases: string[]) {
  const required = new Set(sizes.flatMap((view) => cases.map((name) => view + " " + name)));
  for (const [view, name] of rows)
    assert.ok(required.delete(view + " " + name), "unexpected or duplicate view");
  assert.equal(required.size, 0, "incomplete observations");
}

test("the saved phone inputs do not isolate the arrow, margins or offset", () => {
  const keys = Object.keys(popovers);
  assert.equal(keys.length, 9);
  for (const key of keys) {
    const { root, size } = popovers[key];
    assert.deepEqual(saved[key].size, size);
    const facts = root.popover[0].facts;
    assert.ok(!facts.some(([path]) => path.endsWith(".arrowOffset")));
    for (const item of ["arrowBase()", "arrowHeight()", "popoverLayoutMargins"]) {
      assert.ok(facts.some(([path]) => path.endsWith("." + item)));
    }
    for (const other of keys) {
      if (other === key) continue;
      for (const suffix of ["arrowBase()", "arrowHeight()", "popoverLayoutMargins"]) {
        const strip = (sample: typeof root) => {
          const copy = structuredClone(sample);
          const pane = copy.popover[0];
          pane.facts = pane.facts.filter(([path]) => !path.endsWith("." + suffix));
          return copy;
        };
        assert.notDeepEqual(strip(root), strip(popovers[other].root));
      }
    }
  }
});

test("saved phone text and corner records alone have no complete metric series", () => {
  for (const [key, control] of Object.entries({ ...texts, ...stacks })) {
    if (
      ![
        "text-spacing-before",
        "text-fixed-advance",
        "text-style-tight",
        "text-style-loose",
        "corners-least",
      ].includes(key)
    )
      continue;
    assert.deepEqual(saved[key], { size: control.size });
  }
});

test("a correct frame alone does not qualify a concentric corner", () => {
  const rows = read("../apple-metrics/after.tsv")
    .trim()
    .split("\n")
    .slice(1)
    .map((line) => line.split("\t"))
    .filter(([, name]) => name.startsWith("corners-"));
  const keys = ["corners-given", "corners-zero", "corners-other", "corners-omitted"];
  groups(rows, keys);
  for (const [, name, difference, sdk, box] of rows) {
    assert.equal(sdk, box);
    assert.equal(Number(difference) === 0, name === "corners-omitted");
  }
  assert.throws(() => groups(rows.slice(1), keys), /incomplete/);
  assert.throws(() => groups([...rows, rows[0]], keys), /duplicate/);
});

test("every independent inset has both changed and omitted controls", () => {
  const rows = read("axes.tsv")
    .trim()
    .split("\n")
    .slice(1)
    .map((line) => line.split("\t"));
  const sides = ["left", "right", "top", "bottom"];
  groups(
    rows,
    sides.flatMap((side) => ["given", "other", "omitted"].map((key) => side + "-" + key)),
  );
  for (const view of sizes)
    for (const side of sides) {
      const own = rows.filter(([v, k]) => v === view && k.startsWith(side + "-"));
      assert.equal(new Set(own.map((row) => row[4])).size, 3);
      for (const [, key, box, changes] of own) {
        assert.equal(Number(changes) > 0, !key.endsWith("-given"));
        assert.deepEqual(box.split(",").slice(2), ["64", "40"]);
      }
    }
});
