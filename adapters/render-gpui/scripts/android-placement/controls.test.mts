import assert from "node:assert/strict";
import test from "node:test";
import { cases, names } from "./controls.mts";
import { phases } from "../android-lengths/controls.mts";
test("each independent variant changes a single XML attribute", () => {
  const seen = new Set();
  for (const one of cases) {
    const variants = phases.map((p) => names(one, p));
    const normalized = variants.map(({ id, xml, bitmap }, i) => {
      assert.ok(!seen.has(id));
      seen.add(id);
      const content = bitmap ?? xml;
      assert.ok(!content.includes("$"));
      if (i === 2) return content;
      const needle = "android:" + one.input + '="' + one.values[i] + '"';
      const pos = (one.bitmap ?? one.xml).indexOf("$attribute");
      assert.equal(content.slice(pos, pos + needle.length), needle, one.id);
      return content.slice(0, pos) + content.slice(pos + needle.length);
    });
    assert.equal(new Set(normalized).size, 1, one.id);
    assert.notEqual(one.values[0], one.values[1]);
  }
  assert.equal(seen.size, 165);
});
