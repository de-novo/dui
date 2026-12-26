// Flutter 3.50.4 dart:ui constructors, indexed under their Dartdoc names.
// The native converter receives evaluated arguments, not Dart expressions.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElements } from "../../scripts/platforms/convert.mjs";
import { flutterRules } from "./flutter.mts";

const settings = "painting.TextStyle.fontFeatures";
const variations = "painting.TextStyle.fontVariations";
const feature = (name: string, args = {}) => ({
  api: "dart:ui.FontFeature.FontFeature." + name,
  args,
});
const axis = (name: string, value: unknown) => ({
  api: "dart:ui.FontVariation.FontVariation." + name,
  args: { value: { value } },
});
const fact = (path: string, value: unknown, text = path, unit?: string) => ({
  platform: "Flutter",
  path,
  value,
  ...(unit ? { unit } : {}),
  from: {
    syntax: "inline",
    text,
    location: { file: "font.dart", line: 1, column: 1, start: 0, end: 1 },
  },
});
const read = (...facts: ReturnType<typeof fact>[]) => convertElements([facts])[0];
const features = [
  feature("tabularFigures"),
  feature("enable", { feature: { value: "liga" } }),
  feature("characterVariant", { value: 4 }),
  feature("stylisticSet", { value: 20 }),
  feature("disable", { feature: "liga" }),
  { feature: "tnum", value: 2 },
];
const axes = [
  axis("weight", 600),
  axis("slant", -11.5),
  { axis: "GRAD", value: -35 },
  axis("weight", 450),
  axis("italic", 0.5),
];
const expectedFeatures = {
  kind: "fontFeatures",
  settings: [
    { tag: "cv04", value: 1 },
    { tag: "liga", value: 0 },
    { tag: "ss20", value: 1 },
    { tag: "tnum", value: 2 },
  ],
};
const expectedAxes = {
  kind: "fontVariationAxes",
  axes: [
    { tag: "GRAD", value: -35, origin: "explicit" },
    { tag: "ital", value: 0.5, origin: "explicit" },
    { tag: "slnt", value: -11.5, origin: "explicit" },
    { tag: "wght", value: 450, origin: "explicit" },
  ],
};

test("a Flutter list keeps the last assignment to each tag and emits sorted model settings", () => {
  const f = fact(settings, features);
  const v = fact(variations, axes);
  for (const pair of [
    [f, v],
    [v, f],
  ]) {
    const result = read(...pair);
    assert.deepEqual(result.unresolvedStyle, []);
    assert.deepEqual(
      result.style.find((d) => d.property === "fontFeatures"),
      { property: "fontFeatures", from: f.from, value: expectedFeatures },
    );
    assert.deepEqual(
      result.style.find((d) => d.property === "fontVariationAxes"),
      { property: "fontVariationAxes", from: v.from, value: expectedAxes },
    );
  }
  assert.deepEqual(read(fact(settings, [...features].reverse())).style[0].value, {
    kind: "fontFeatures",
    settings: [
      { tag: "cv04", value: 1 },
      { tag: "liga", value: 1 },
      { tag: "ss20", value: 1 },
      { tag: "tnum", value: 1 },
    ],
  });
});

test("feature and axis settings stay with the text style's own part and state", () => {
  for (const [path, on, state] of [
    ["widgets.Text.style"],
    ["widgets.DefaultTextStyle.style"],
    ["material.TextTheme.bodyLarge", "bodyLarge"],
    ["material.InputDecoration.errorStyle", "error", "error"],
    ["material.TabBar.labelStyle", "label", "selected"],
  ]) {
    const input = fact(path, {
      fontFeatures: { value: features },
      fontVariations: { value: axes },
      fontSize: { value: 16, unit: "dp" },
    });
    const result = read(input);
    const target = on ? result.parts?.[0] : result;
    assert.deepEqual(result.unresolvedStyle, [], path);
    if (on) {
      assert.deepEqual(result.style, []);
      assert.equal(result.parts?.length, 1);
      assert.equal(result.parts?.[0].on, on);
      assert.equal(result.parts?.[0].state, state);
    }
    assert.deepEqual(target?.unresolvedStyle, [], path);
    assert.deepEqual(
      target?.style,
      [
        {
          property: "fontSize",
          value: { kind: "length", value: 16, unit: "dp" },
          from: input.from,
        },
        { property: "fontFeatures", value: expectedFeatures, from: input.from },
        { property: "fontVariationAxes", value: expectedAxes, from: input.from },
      ],
      path,
    );
  }
});

test("text decoration keeps its write when earlier font settings are omitted or supplied", () => {
  for (const path of ["widgets.Text.style", "widgets.DefaultTextStyle.style"]) {
    const decoration = { value: ["lineThrough", "underline"] };
    for (const withFonts of [false, true]) {
      const input = fact(path, {
        decoration,
        ...(withFonts && { fontVariations: { value: axes }, fontFeatures: { value: features } }),
      });
      const result = read(input);
      assert.deepEqual(result.unresolvedStyle, [], path);
      const fonts = withFonts
        ? [
            { property: "fontFeatures", value: expectedFeatures, from: input.from },
            { property: "fontVariationAxes", value: expectedAxes, from: input.from },
          ]
        : [];
      assert.deepEqual(
        result.style,
        [
          ...fonts,
          {
            property: "textDecorationLine",
            value: { kind: "keyword", value: "underline line-through" },
            from: input.from,
          },
        ],
        path,
      );
    }
  }
});

test("omission leaves other fields alone, while an explicit empty list resets the setting", () => {
  const size = fact("widgets.Text.style", { fontSize: { value: 14, unit: "dp" } });
  assert.deepEqual(
    read(size).style.map((d) => d.property),
    ["fontSize"],
  );
  for (const path of [settings, variations]) {
    const result = read(fact(path, []));
    assert.deepEqual(result.unresolvedStyle, []);
    assert.deepEqual(result.style[0].value, { kind: "keyword", value: "normal" });
  }
  const resolved = read(
    fact(settings, { liga: false, smcp: true }),
    fact(variations, { wght: 500 }),
  );
  assert.deepEqual(resolved.unresolvedStyle, []);
  assert.deepEqual(resolved.style.find((d) => d.property === "fontFeatures")?.value, {
    kind: "fontFeatures",
    settings: [
      { tag: "liga", value: 0 },
      { tag: "smcp", value: 1 },
    ],
  });
});

test("unknown tags, constructors, extra arguments and units cannot silently drop one list member", () => {
  for (const bad of [
    fact(settings, [...features, feature("unknown")]),
    fact(settings, [feature("new", { feature: "bad", value: 2 })]),
    fact(settings, [feature("alternative", { value: { value: 2, unit: "px" } })]),
    fact(settings, [feature("tabularFigures", { enabled: false })]),
    fact(settings, [feature("stylisticSet", { value: 21 })]),
    fact(variations, [...axes, axis("slant", 90)]),
    fact(variations, [{ axis: "wght" }]),
    fact(variations, [feature("fractions")]),
    fact("widgets.Text.style", { fontFeatures: { value: features, unit: "dp" } }),
    fact("widgets.Text.style", { fontVariations: { value: [axis("width", -1)] } }),
    { ...fact(settings, features), unit: "dp" },
  ]) {
    const result = read(bad);
    assert.ok(result.unresolvedStyle.length > 0, bad.path);
    assert.ok(
      !result.style.some((d) => ["fontFeatures", "fontVariationAxes"].includes(d.value.kind)),
    );
  }
});

test("the Flutter transport replaces duplicate inputs in place and leaves other declarations intact", () => {
  const a = fact(settings, [feature("fractions")], "first");
  const same = fact(settings, [feature("fractions")], "second");
  const other = fact(variations, axes);
  const unknown = fact(settings, [feature("unknown")], "unknown");
  const last = fact(settings, { kern: false }, "unmodified");
  const facts = [a, other, same, unknown, last];
  const result = flutterRules.flutterOpenType({
    rule: { by: "flutterOpenType", field: "fontFeatures" },
    facts,
    read: [a, same, unknown, last],
    environment: [],
  });
  assert.equal(result.instead.size, 4);
  assert.equal(result.instead.has(other), false);
  assert.deepEqual(result.instead.get(a), [{ ...a, value: { frac: 1 } }]);
  assert.deepEqual(result.instead.get(same), [{ ...same, value: { frac: 1 } }]);
  assert.match(result.instead.get(unknown)[0].problem, /Invalid Flutter/);
  assert.equal(result.instead.get(last)[0], last);
  const interleaved = read(a, fact("painting.TextStyle.fontSize", 16, "middle", "dp"), same);
  assert.deepEqual(
    interleaved.style.map((d) => d.from.text),
    ["first", "middle", "second"],
  );
});
