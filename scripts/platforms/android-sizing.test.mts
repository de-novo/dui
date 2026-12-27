import assert from "node:assert/strict";
import test from "node:test";
import { textSizing } from "./android-sizing.mts";

test("the density is a supplied fact and never a guessed scale", () => {
  const mode = {
    property: "textFit",
    value: { kind: "keyword", value: "grow-shrink" },
    from: "uniform",
  };
  const attrs = { autoSizeTextType: "uniform" };
  const apply = (density?: number, extra: Record<string, string> = {}, tag = "TextView") => {
    const style: Parameters<typeof textSizing>[0] = [mode];
    textSizing(style, tag, { ...attrs, ...extra }, density);
    return style.slice(1);
  };
  const placement = {
    property: "glyphPlacement",
    value: { kind: "keyword", value: "pixel" },
    from: "uniform",
  };
  for (const density of [1, 2, 2.625])
    assert.deepEqual(apply(density), [
      placement,
      {
        property: "textFitStep",
        value: { kind: "length", value: 1 / density, unit: "px" },
        from: "uniform",
      },
    ]);
  for (const bad of [undefined, 0, -1, NaN, Infinity, Number.MIN_VALUE])
    assert.deepEqual(apply(bad), []);
  for (const key of ["autoSizePresetSizes", "autoSizeStepGranularity"])
    assert.deepEqual(apply(2, { [key]: "?attr/unresolved" }), [placement]);
  assert.deepEqual(apply(2, { autoSizeTextType: "?attr/unresolved" }), []);
  const explicit = [mode, { ...placement, value: { kind: "keyword", value: "free" } }];
  textSizing(explicit, "TextView", attrs, 2);
  assert.deepEqual(
    explicit.filter((d) => d.property === "glyphPlacement").map((d) => d.value.value),
    ["free"],
  );
  assert.deepEqual(apply(2, {}, "EditText"), []);
});
test("literal px sizes resolve only on a TextView and leave SP defaults intact", () => {
  for (const [property, attribute] of [
    ["fontSize", "textSize"],
    ["textFitMinimumSize", "autoSizeMinTextSize"],
    ["textFitMaximumSize", "autoSizeMaxTextSize"],
    ["textFitStep", "autoSizeStepGranularity"],
  ]) {
    const make = (unit: string) => ({
      property,
      from: "xml",
      value: { kind: "length", unit, value: 17 },
    });
    for (const [tag, literal, expected] of [
      ["TextView", "17px", 8.5],
      ["android.widget.TextView", "17px", 8.5],
      ["EditText", "17px", 17],
      ["TextView", "@dimen/px", 17],
    ] as const) {
      const style = [make("sp"), make("px")];
      textSizing(style, tag, { [attribute]: literal }, 2);
      assert.equal(style[0].value.value, 17);
      assert.equal(style[1].value.value, expected);
    }
  }
});

test("only the same XML source span can supply a resolved device measurement", () => {
  const location = { file: "layout.xml", start: 24, end: 50 };
  const from = { location, text: 'a:textSize="@dimen/device"' };
  for (const [source, expected] of [
    [{ ...location }, 21],
    [{ ...location, file: "different.xml" }, 42],
    [{ ...location, start: 23 }, 42],
    [{ ...location, end: 51 }, 42],
  ] as const) {
    const style = [
      { property: "fontSize", value: { kind: "length", unit: "px", value: 42 }, from },
    ];
    const fact = { path: "R.attr.textSize", from: { location: source }, value: 42, unit: "px" };
    textSizing(style, "TextView", { textSize: "@dimen/device" }, 2, [], [fact]);
    assert.equal(style[0].value.value, expected);
    assert.equal(style[0].from, from);
  }
});
