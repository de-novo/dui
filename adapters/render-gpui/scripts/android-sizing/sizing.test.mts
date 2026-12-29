import assert from "node:assert/strict";
import test from "node:test";
import { cases, phases, strokes } from "./controls.mts";
test("each control varies only one declaration", () => {
  const { layouts, drawables } = cases();
  const controls = [...layouts].filter(([name]) => name.startsWith("fixed_"));
  assert.equal(layouts.size - controls.length, 99);
  assert.equal(controls.length, 12);
  for (const [name, xml] of controls) {
    assert.doesNotMatch(xml, /autoSize/);
    assert.equal(
      xml.replace(/ android:includeFontPadding="(true|false)"/, ""),
      layouts.get(name.replace(/_[^_]+$/, "_omitted")),
    );
  }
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
