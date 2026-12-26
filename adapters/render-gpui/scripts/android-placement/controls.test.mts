import assert from "node:assert/strict";
import test from "node:test";
import { cases, names } from "./controls.mts";
import { phases } from "../android-lengths/controls.mts";
test("each independent variant changes a single XML attribute", () => {
  const seen = new Set();
  for (const one of cases) {
    const variants = phases.map((p) => names(one, p));
    const normalized = variants.map(({ id, xml, bitmap }) => {
      assert.ok(!seen.has(id));
      seen.add(id);
      const content = bitmap ?? xml;
      assert.ok(!content.includes("$"));
      return content.replace(new RegExp("android:" + one.input + '="[^"]+"'), "");
    });
    assert.equal(new Set(normalized).size, 1, one.id);
    for (const [i, value] of one.values.entries()) {
      assert.ok(
        (variants[i].bitmap ?? variants[i].xml).includes(
          "android:" + one.input + '="' + value + '"',
        ),
      );
    }
    assert.notEqual(one.values[0], one.values[1]);
  }
  assert.equal(seen.size, 126);
});
