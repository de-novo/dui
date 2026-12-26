import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { repoRoot } from "../chrome-models.mjs";
import { androidPictureDensity, androidTree } from "../style-cases.mjs";

const { system, cases } = JSON.parse(
  readFileSync(join(repoRoot, "rules/controls/measured/android-layouts.v1.json"), "utf8"),
);

test("the selected layoutlib picture identifies the recorded screen density", () => {
  for (const scale of [1, 2]) {
    assert.equal(androidPictureDensity(system, scale), scale);
    for (const name of ["layout.auto_size_step", "layout.auto_size_presets"]) {
      const one = cases[name];
      for (const scheme of ["light", "dark"]) {
        assert.ok(one.scenes[scheme]);
        const node = androidTree(one, scheme, system, scale);
        assert.deepEqual(node.unresolvedStyle ?? [], []);
        const style = new Map(node.style.map(({ property, value }) => [property, value]));
        assert.equal(style.get("glyphPlacement")?.value, "pixel");
        if (name === "layout.auto_size_step") {
          assert.deepEqual(style.get("textFitStep"), { kind: "length", unit: "sp", value: 7 });
        } else {
          assert.equal(style.get("textFitStep"), undefined);
          assert.equal(style.get("textFitSizes")?.value, '"12 17 40"');
        }
      }
    }
  }
});

test("a presentation scale without the matching Android screen stays unresolved", () => {
  const one = cases["layout.auto_size_step"];
  for (const [record, scale] of [
    [undefined, 2],
    [{}, 1],
    [{ scales: [2] }, 1],
    [system, 1.5],
    [{ scales: [3] }, 3],
  ] as const) {
    assert.equal(androidPictureDensity(record, scale), undefined);
    const node = androidTree(one, "light", record, scale);
    assert.ok(
      node.unresolvedStyle?.some(
        (d) =>
          d !== null &&
          typeof d === "object" &&
          "reason" in d &&
          typeof d.reason === "string" &&
          /density/.test(d.reason),
      ),
    );
    assert.ok(!node.style.some((d) => d.property === "glyphPlacement"));
  }
});
