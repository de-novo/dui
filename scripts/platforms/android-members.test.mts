// The declarations below use only the SDK's public input values. Compare
// split facts to the existing whole-object path and the independent controls.
import assert from "node:assert/strict";
import test from "node:test";
import { androidLayout } from "./android.mjs";
import { convertElements } from "../../adapters/native-map/offline-styles.mts";

const from = {
  syntax: "inline",
  text: "shape",
  location: { file: "example", line: 1, column: 1, start: 0, end: 5 },
};
const c = "androidx.compose.ui.";
const a = "R.attr.";
const fact = (path: string, value: unknown, unit?: string, direction?: "ltr" | "rtl") => ({
  platform: path.startsWith(a) ? "Android" : "Compose",
  path,
  value,
  unit,
  direction,
  from,
});
type Fact = ReturnType<typeof fact>;
const dim = (value: number, unit = "dp") => ({ value, unit });
const tag = (value: string) => ({ value });
function result(...facts: Fact[]) {
  const [out] = convertElements([facts]);
  assert.equal(out.parts?.length ?? 0, 0);
  return out;
}
function values(...facts: Fact[]) {
  const out = result(...facts);
  assert.deepEqual(out.unresolvedStyle, []);
  return Object.fromEntries(out.style.map((d) => [d.property, d.value]));
}
function rejected(...facts: Fact[]) {
  const out = result(...facts);
  assert.ok(out.unresolvedStyle.length > 0);
  assert.ok(out.style.every((d) => d.value.kind === "unresolved"));
}
// Deletion may leave an incomplete declaration. A different, valid SDK
// value must independently change the model, even when deletion is invalid.
function controls(facts: Fact[], alternates: unknown[], property: string) {
  assert.equal(facts.length, alternates.length);
  const full = values(...facts)[property];
  assert.ok(full);
  for (const [i, f] of facts.entries()) {
    const other = facts.with(i, { ...f, value: alternates[i] });
    const wrong = values(...other)[property];
    assert.ok(wrong, f.path);
    assert.notDeepEqual(wrong, full, f.path);
    const off = result(...facts.filter((_, j) => i !== j));
    assert.notDeepEqual(off.style.find((d) => d.property === property)?.value, full, f.path);
  }
  return full;
}

const startColor = [0, 128, 255, 255],
  endColor = [255, 128, 0, 255],
  centerColor = [255, 255, 0, 255];
const stops = [fact(a + "startColor", startColor), fact(a + "endColor", endColor)];
function fill(gradient: object) {
  return values(fact(a + "background", { drawable: "shape", gradient })).fillLayers;
}

// https://developer.android.com/guide/topics/resources/drawable-resource#Shape
// SDK 37.2 res/values/attrs.xml, GradientDrawableGradient.
test("Android gradient stops, orientation and type have distinct effects", () => {
  const linear = [...stops, fact(a + "centerColor", centerColor), fact(a + "angle", 90)];
  const value = controls(linear, [endColor, startColor, startColor, 180], "fillLayers");
  assert.deepEqual(value, fill({ startColor, endColor, centerColor, angle: 90 }));
  assert.deepEqual(values(...stops).fillLayers, fill({ startColor, endColor, angle: 0 }));
  const sweep = controls(
    [...stops, fact(a + "type", "sweep")],
    [centerColor, centerColor, "linear"],
    "fillLayers",
  );
  assert.deepEqual(sweep, fill({ type: "sweep", startColor, endColor }));
  const radial = [
    ...stops,
    fact(a + "type", "radial"),
    fact(a + "gradientRadius", 15, "dp"),
    fact(a + "centerX", 0.3),
    fact(a + "centerY", 0.7),
  ];
  const expected = fill({
    type: "radial",
    startColor,
    endColor,
    gradientRadius: dim(15),
    centerX: 0.3,
    centerY: 0.7,
  });
  assert.deepEqual(values(...radial.reverse()).fillLayers, expected);
  const [y, x, radius, type, ...colors] = radial;
  for (const [f, n] of [
    [x, 0.6],
    [y, 0.2],
    [radius, 24],
  ] as const) {
    const i = radial.indexOf(f);
    assert.notDeepEqual(values(...radial.with(i, { ...f, value: n })).fillLayers, expected);
    assert.notDeepEqual(
      result(...radial.filter((v) => v !== f)).style.find((d) => d.property === "fillLayers")
        ?.value,
      expected,
    );
  }
  rejected(...colors, type);
  rejected(...colors, type, { ...radius, unit: "percent" });
  rejected(...colors, type, { ...radius, value: 0 });
  rejected(...colors, type, radius, { ...x, value: 1.25 });
});

test("only gradient attributes on a shape can share separate XML source spans", () => {
  const attrs =
    'a:type="radial" a:startColor="#0080ff" a:gradientRadius="15dp" a:endColor="#ff8000"';
  const shape = (tag: string, fields: string) => {
    const xml = `<shape xmlns:a="http://schemas.android.com/apk/res/android"><${tag} ${fields}/></shape>`;
    const [, child]: ReturnType<typeof convertElements> = androidLayout(
      "res/drawable/paint.xml",
      xml,
    );
    return child.style.find((d) => d.property === "fillLayers");
  };
  const paint = shape("gradient", attrs);
  assert.deepEqual(
    paint?.value,
    fill({ type: "radial", startColor, endColor, gradientRadius: dim(15) }),
  );
  assert.equal(paint?.from.text, attrs);
  assert.equal(shape("View", attrs), undefined);
  assert.equal(shape("gradient", attrs.replace("15dp", "25%")), undefined);
  assert.equal(shape("gradient", attrs + ' a:useLevel="true"'), undefined);
});

test("ambiguous records, unresolved stops and unsupported geometry stay open", () => {
  rejected(stops[0]);
  rejected(...stops, stops[1]);
  rejected(stops[0], { ...stops[1], from: { ...from, text: "other" } });
  rejected(...stops, fact(a + "useLevel", true));
  rejected(...stops, fact(a + "centerColor", undefined));
  rejected(...stops, fact(a + "angle", 45));
  rejected(...stops, fact(a + "angle", 90, "dp"));
  rejected(...stops, fact(a + "type", "unknown"));
  rejected(...stops, fact(a + "centerColor", centerColor), fact(a + "centerX", 0.2));
});

// AndroidX 1.14.0-alpha01, ui-text/commonMain, style/LineHeightStyle.kt,
// style/TextDecoration.kt, style/TextIndent.kt and BackgroundAnnotation.kt.
// https://developer.android.com/reference/kotlin/androidx/compose/ui/text/style/LineHeightStyle
const style = c + "text.style.";
test("both observed trim flags, the four line modes and the decoration mask", () => {
  const flags = (top: boolean, bottom: boolean) => [
    fact(style + "LineHeightStyle.Trim.trimsFirstLineTop", top),
    fact(style + "LineHeightStyle.Trim.trimsLastLineBottom", bottom),
  ];
  controls(flags(true, true), [false, false], "textBoxTrim");
  rejected(flags(true, false)[0]);
  rejected(flags(true, false)[1]);
  rejected({ ...flags(true, true)[0], value: 1 }, flags(true, true)[1]);
  for (const [n, trim] of ["None", "FirstLineTop", "LastLineBottom", "Both"].entries()) {
    assert.deepEqual(
      values(...flags(Boolean(n & 1), Boolean(n & 2))),
      values(fact(style + "LineHeightStyle.trim", trim)),
    );
  }
  const mode = style + "LineHeightStyle.mode";
  for (const key of ["Fixed", "Minimum", "PerLine", "Tight"]) {
    const whole = values(
      fact(c + "text.TextStyle.lineHeightStyle", {
        alignment: tag("Center"),
        trim: tag("None"),
        mode: tag(key),
      }),
    );
    assert.deepEqual(
      controls([fact(mode, key)], [key === "Tight" ? "Fixed" : "Tight"], "lineHeightMode"),
      whole.lineHeightMode,
    );
  }
  rejected(fact(mode, "Auto"));
  const mask = style + "TextDecoration.mask";
  for (const [n, lines] of [
    ["None"],
    ["Underline"],
    ["LineThrough"],
    ["Underline", "LineThrough"],
  ].entries()) {
    const whole = values(fact(c + "text.TextStyle.textDecoration", lines));
    assert.deepEqual(
      controls([fact(mask, n)], [3 - n], "textDecorationLine"),
      whole.textDecorationLine,
    );
  }
  for (const n of [-1, 4, 1.5]) rejected(fact(mask, n));
});

test("paragraph indentation accounts for the other lines once and handles each zero default", () => {
  const first = fact(style + "TextIndent.firstLine", 9, "sp"),
    rest = fact(style + "TextIndent.restLine", 3, "sp");
  controls([first, rest], [1, 4], "textIndent");
  for (const facts of [[first, rest], [rest], [first]]) {
    const whole = values(
      fact(c + "text.TextStyle.textIndent", {
        firstLine: dim(facts.includes(first) ? 9 : 0, "sp"),
        restLine: dim(facts.includes(rest) ? 3 : 0, "sp"),
      }),
    );
    assert.deepEqual(values(...facts), whole);
  }
  assert.deepEqual(values(first, rest).textIndent, { kind: "length", ...dim(6, "sp") });
  rejected(first, { ...rest, unit: "em" });
  rejected(first, { ...rest, value: -1 });
  rejected(first, { ...rest, value: undefined });
});

// https://developer.android.com/reference/kotlin/androidx/compose/ui/graphics/Shadow
test("text shadow keeps pixel geometry, distinct from a dp box shadow", () => {
  const field = c + "graphics.Shadow.";
  const offset = { x: 4, y: 3 };
  const facts = [
    fact(field + "color", startColor),
    fact(field + "offset", offset, "px"),
    fact(field + "blurRadius", 5, "px"),
  ];
  const shadow = controls(facts, [endColor, { x: -2, y: 6 }, 10], "textShadow");
  assert.deepEqual(
    shadow,
    values(fact(c + "text.TextStyle.shadow", { color: startColor, offset, blurRadius: 5 }, "px"))
      .textShadow,
  );
  for (const [i, f] of facts.entries()) rejected(...facts.with(i, { ...f, unit: "dp" }));
  rejected(...facts.slice(1));
  rejected(...facts.with(2, { ...facts[2], value: -1 }));
});

test("annotation spread is physical, signed, and requires direction for asymmetric edges", () => {
  const prefix = c + "text.BackgroundAnnotation.";
  const sides = { left: dim(3), right: dim(7), top: dim(2), bottom: dim(-1) };
  for (const direction of ["ltr", "rtl"] as const) {
    const facts = Object.entries(sides).map(([side, d]) =>
      fact(prefix + "SpreadValues." + side, d.value, "dp", direction),
    );
    assert.deepEqual(
      values(...facts),
      values(fact(prefix + "spread", sides, undefined, direction)),
    );
    for (const [i, f] of facts.entries()) {
      const prop = ["Start", "End", "Top", "Bottom"][direction === "rtl" && i < 2 ? 1 - i : i];
      controls([f], [9], "textBackgroundSpread" + prop);
    }
  }
  rejected(fact(prefix + "SpreadValues.left", 3, "dp"));
  rejected(fact(prefix + "SpreadValues.top", 2, "sp"));
});

const foundation = "androidx.compose.foundation.";
const layout = foundation + "layout.";
const receiver = (owner: string, path: string, value: unknown, unit?: string) => ({
  ...fact(c + path, value, unit, "rtl"),
  owner,
});

test("Compose uses the consumer to choose both axes of an observed bias", () => {
  for (const [name, x, y] of [
    ["BoxKt.Box", "justifyItems", "alignItems"],
    ["BoxScope.align", "justifySelf", "alignSelf"],
  ]) {
    const owner = layout + name;
    const horizontal = receiver(owner, "BiasAlignment.horizontalBias", -1);
    const vertical = receiver(owner, "BiasAlignment.verticalBias", 1);
    assert.deepEqual(values(horizontal, vertical), {
      [x]: { kind: "keyword", value: "start" },
      [y]: { kind: "keyword", value: "end" },
    });
    assert.deepEqual(values(vertical, horizontal), values(horizontal, vertical));
    const moved = values({ ...horizontal, value: 0 }, vertical);
    assert.equal(moved[x].value, "center");
    assert.deepEqual(moved[y], values(horizontal, vertical)[y]);
    for (const d of result(horizontal, vertical).style) assert.deepEqual(d.from, from);
    rejected(horizontal);
    rejected(horizontal, { ...vertical, owner: "app.Box" });
    rejected({ ...horizontal, value: 0.25 }, vertical);
    rejected(horizontal, { ...vertical, from: { ...from, text: "another call" } });
  }
  const abs = receiver(layout + "ColumnScope.align", "BiasAbsoluteAlignment.Horizontal.bias", -1);
  assert.equal(values(abs).alignSelf.value, "end");
  assert.equal(values({ ...abs, direction: "ltr" }).alignSelf.value, "start");
  rejected({ ...abs, direction: undefined });
  rejected({ ...abs, owner: layout + "RowScope.align" });
});

test("Compose DpSize and resolved outlines require complete, matching inputs", () => {
  for (const key of ["size", "requiredSize"]) {
    const owner = layout + "SizeKt." + key;
    const width = receiver(owner, "unit.DpSize.width", 17, "dp");
    const height = receiver(owner, "unit.DpSize.height", 11, "dp");
    const pair = values(width, height);
    assert.deepEqual(pair, {
      width: { kind: "length", ...dim(17) },
      height: { kind: "length", ...dim(11) },
    });
    assert.deepEqual(values(height, width), pair);
    assert.deepEqual(values({ ...width, value: 25 }, height).width, { kind: "length", ...dim(25) });
    rejected(height);
    rejected({ ...width, unit: "px" }, height);
    rejected({ ...width, owner: "app.Shape" }, height);
  }
  const outline = (r: number) => ({
    shape: "Outline",
    outline: {
      roundRect: {
        rect: { left: 1, top: 2, right: 24, bottom: 13 },
        radii: [{ x: r, y: r }],
      },
    },
  });
  const part = {
    ...fact(foundation + "shape.RoundedCornerShape.createOutline", outline(3)),
    owner: c + "draw.ClipKt.clip",
  };
  const clip = values(part);
  assert.ok(clip.clipShape);
  assert.equal(clip.boxShape, undefined);
  assert.notDeepEqual(clip, values({ ...part, value: outline(4) }));
  const fill = values({ ...part, owner: foundation + "BackgroundKt.background" });
  assert.ok(fill.boxShape);
  assert.equal(fill.clipShape, undefined);
  rejected({ ...part, owner: "app.Round" });
  rejected({ ...part, value: outline(-1) });
});
