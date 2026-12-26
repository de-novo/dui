import assert from "node:assert/strict";
import test from "node:test";
import { cases, phases, strokes } from "./controls.mts";
import { textSizeStep } from "../../../../scripts/platforms/android-sizing.mts";

test("the density is a supplied fact and never a guessed scale", () => {
  const mode = {
    property: "textFit",
    value: { kind: "keyword", value: "grow-shrink" },
    from: "uniform",
  };
  const attrs = { autoSizeTextType: "uniform" };
  const apply = (density?: number, extra: Record<string, string> = {}, tag = "TextView") => {
    const style: Parameters<typeof textSizeStep>[0] = [mode];
    textSizeStep(style, tag, { ...attrs, ...extra }, density);
    return style.slice(1);
  };
  for (const density of [1, 2, 2.625])
    assert.deepEqual(apply(density), [
      {
        property: "textFitStep",
        value: { kind: "length", value: 1 / density, unit: "px" },
        from: "uniform",
      },
    ]);
  for (const bad of [undefined, 0, -1, NaN, Infinity, Number.MIN_VALUE])
    assert.deepEqual(apply(bad), []);
  for (const key of ["autoSizePresetSizes", "autoSizeStepGranularity", "autoSizeTextType"])
    assert.deepEqual(apply(2, { [key]: "?attr/unresolved" }), []);
  assert.deepEqual(apply(2, {}, "EditText"), []);
});
test("each control varies only one declaration", () => {
  const { layouts, drawables } = cases();
  assert.equal(layouts.size, 58);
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
