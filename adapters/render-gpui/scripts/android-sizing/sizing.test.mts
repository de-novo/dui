import assert from "node:assert/strict";
import test from "node:test";
import { cases, phases, strokes } from "./controls.mts";
test("each control varies only one declaration", () => {
  const { layouts, drawables } = cases();
  assert.equal(layouts.size, 85);
  for (const kind of strokes) {
    const set = phases.map((p) => drawables.get(kind + "_" + p));
    assert.equal(new Set(set).size, phases.length);
    assert.equal(
      new Set(
        set.map((s) =>
          s?.replace(kind === "gap" ? /android:dashGap="\d+dp"/ : /android:dashWidth="\d+dp"/, ""),
        ),
      ).size,
      1,
    );
  }
});
