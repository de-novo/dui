import assert from "node:assert/strict";
import test from "node:test";
import { convertNativeStyles, inputWrites } from "./style-facts.mjs";
import { call, registeredValue, rustValue } from "./rust.mts";

const source = (line) => ({ syntax: "inline", text: "影", location: { file: "画", line, column: 1, start: 0, end: 3 } });
const fact = (input, value, unit, line = 1) => {
  const [platform, ...path] = input.split("/");
  return { platform, path: path.join("/"), value, unit, from: source(line) };
};
const ink = [0, 1, 254, 255];
const only = (facts) => {
  const rows = convertNativeStyles(facts);
  assert.equal(rows.length, 1);
  return rows[0].style.value;
};

test("one shadow requires one declaration unless the source reader joins its parts", () => {
  const parts = [["Color", ink], ["Dx", -3], ["Dy", 0], ["Radius", 2]].map(([name, v], i) =>
    fact("Android/R.attr.shadow" + name, v, i ? "px" : undefined, i + 1));
  assert.ok(convertNativeStyles(parts).every((r) => r.unresolvedStyle));
  const joined = source(9);
  joined.callback = () => 2;
  let calls = 0;
  const combine = (origins) => {
    calls++;
    origins.forEach((origin, i) => assert.equal(origin, parts[i].from));
    return joined;
  };
  const [row] = convertNativeStyles(parts, combine);
  assert.equal(row.style.from, joined);
  assert.equal(row.index, 3);
  assert.deepEqual(row.style.value.layers[0], {
    x: { value: -3, unit: "px" }, y: { value: 0, unit: "px" }, blur: { value: 2, unit: "px" }, color: "#0001feff",
  });
  const duplicate = convertNativeStyles([...parts, parts[0]], combine);
  assert.equal(calls, 1);
  assert.equal(duplicate.length, 5);
  assert.ok(duplicate.every((r) => r.unresolvedStyle.reason === "Incomplete, ambiguous or invalid native text shadow"));
  assert.deepEqual(convertNativeStyles(parts.with(3, { ...parts[3], value: 0 }), () => joined)[0].style.value.layers, []);
});

test("UIKit nil clears ink while omitted and malformed colors stay unresolved", () => {
  const label = (v) => fact("iOS/UIKit.UILabel.shadowColor", v);
  assert.deepEqual(only([label(null)]).layers, []);
  for (const v of [undefined, NaN, Infinity, false, [1, 2, 3, 256]]) {
    assert.ok(convertNativeStyles([label(v)])[0].unresolvedStyle);
  }
  const base = "ReactNative/TextStyle.textShadow";
  const offset = fact(base + "Offset", { width: 2, height: -1 }, "dp");
  const rest = [fact(base + "Color", ink), fact(base + "Radius", 0, "dp")];
  assert.equal(only([offset, ...rest]).layers[0].blur.value, 0);
  offset.value.extra = undefined;
  assert.ok(convertNativeStyles([offset, ...rest]).every((r) => r.unresolvedStyle));
});

test("CSS reverses paint order, Flutter doubles sigma and Compose and UIKit retain radius", () => {
  const shadow = { x: 1, y: 0, blur: 4 };
  const css = (v) => fact("GTK/Gtk.text-shadow", v, "px");
  const { layers } = only([css([shadow, { ...shadow, color: ink }])]);
  assert.equal(layers[0].color, "#0001feff");
  assert.equal(Object.hasOwn(layers[1], "color"), false);
  for (const v of [[{ ...shadow, color: undefined }], [{ ...shadow, unknown: undefined }], Array(33).fill(shadow)]) {
    assert.ok(convertNativeStyles([css(v)])[0].unresolvedStyle);
  }
  const flutter = fact("Flutter/painting.TextStyle.shadows", [{ offset: { dx: 1, dy: 0 }, color: ink, blurSigma: 2 }], "dp");
  const compose = fact("Compose/androidx.compose.ui.text.TextStyle.shadow", { offset: { x: 1, y: 0 }, color: ink, blurRadius: 4 }, "px");
  const ios = fact("iOS/UIKit.NSAttributedString.Key.shadow", { shadowOffset: { width: 1, height: 0 }, shadowColor: ink, shadowBlurRadius: 4 }, "dp");
  for (const f of [flutter, compose, ios]) assert.equal(only([f]).layers[0].blur.value, 4);
});

test("later view parts replace in place and retain the last source, including across other declarations", () => {
  const last = fact("Qt/Item.scale", 0, undefined, 3);
  last.from.self = last.from;
  const facts = [fact("Qt/Item.scale", NaN), fact("Qt/Item.rotation", 12), last];
  const [result] = convertNativeStyles(facts);
  const opaque = { apply: () => 2 };
  opaque.self = opaque;
  assert.deepEqual(convertNativeStyles([{ ...facts[0], value: opaque }, last])[0].style.value.operations, [{ scale: { x: 0, y: 0 } }]);
  assert.equal(result.style.from, last.from);
  assert.deepEqual(result.style.value.operations, [{ scale: { x: 0, y: 0 } }, { rotate: { degrees: 12 } }]);
  const css = fact("GTK/Gtk.opacity", 0.5);
  assert.equal(only([css, fact("GTK/Widget.opacity", 0.2), { ...css, value: 0.9 }]).value, 0.9 * 0.2);
  for (const value of [-1, 2, Infinity, NaN, null, "1"]) assert.ok(convertNativeStyles([{ ...css, value }])[0].unresolvedStyle);
});

test("axes merge by tag in original order with explicit origins and named stretch", () => {
  const map = fact("Flutter/painting.TextStyle.fontVariations", { wght: 500, wdth: 100 });
  const value = only([map, fact("Flutter/widgets.Icon.fill", 0), fact("Flutter/widgets.Icon.weight", 600)]);
  assert.deepEqual(value.axes.map(({ tag, value, origin }) => [tag, value, origin]), [["wght", 600, "explicit"], ["wdth", 100, "explicit"], ["FILL", 0, "explicit"]]);
  assert.equal(only([fact("GTK/Gtk.font-stretch", "condensed")]).axes[0].value, 75);
  assert.ok(convertNativeStyles([{ ...map, value: { bad: 1 } }])[0].unresolvedStyle);
});

test("registry precedence, direction and the last context assignment are preserved", () => {
  const left = fact("ReactNative/ViewStyle.paddingLeft", 8, "dp");
  assert.deepEqual(inputWrites("ReactNative/ViewStyle.paddingLeft"), [{ property: "paddingStart", precedence: 3 }, { property: "paddingEnd", precedence: 3 }]);
  assert.match(convertNativeStyles([{ ...left, swapSides: false }])[0].unresolvedStyle.reason, /text direction/);
  for (const swapSides of [false, true]) {
    const [r] = convertNativeStyles([{ ...left, direction: "rtl", swapSides }]);
    assert.equal(r.style.property, swapSides ? "paddingStart" : "paddingEnd");
    assert.equal(r.precedence, 3);
  }
  const background = fact("macOS/AppKit.NSTextField.backgroundColor", ink);
  const draws = fact("macOS/AppKit.NSTextField.drawsBackground", true);
  assert.equal(convertNativeStyles([background, draws, { ...draws, value: false }])[0].style.value.value, "#00000000");
  assert.match(convertNativeStyles([background])[0].unresolvedStyle.reason, /drawsBackground/);
  for (const platform of ["iOS", "macOS"]) {
    const offset = fact(platform + "/SwiftUICore.View.offset(x:y:)", { x: { value: -1, unit: "dp" }, y: { value: 0, unit: "dp" } });
    assert.equal(only([offset]).operations[0].translate.x.value, -1);
  }
});

test("label shadow joins retain the original objects and distinguish missing ink from a clear", () => {
  const color = fact("iOS/UIKit.UILabel.shadowColor", ink, undefined, 1);
  const offset = fact("iOS/UIKit.UILabel.shadowOffset", { width: -2, height: 0 }, "dp", 2);
  assert.ok(convertNativeStyles([color, offset]).every((row) => row.unresolvedStyle));
  const joined = source(5);
  joined.self = joined;
  const calls = [];
  const merge = (origins) => { calls.push(origins); return joined; };
  const [row] = convertNativeStyles([color, offset], merge);
  assert.equal(row.style.from, joined);
  assert.equal(row.index, 1);
  assert.equal(calls[0][0], color.from);
  assert.equal(calls[0][1], offset.from);
  assert.equal(row.style.value.layers[0].x.value, -2);
  assert.ok(convertNativeStyles([color, color, offset], merge).every((r) => r.unresolvedStyle));
  assert.equal(calls.length, 1);
  for (const value of [undefined, NaN, Infinity, false]) {
    assert.ok(convertNativeStyles([{ ...color, value }, offset], merge).every((r) => r.unresolvedStyle));
  }
  assert.equal(calls.length, 5);
  assert.deepEqual(convertNativeStyles([{ ...color, value: null }, offset], merge)[0].style.value.layers, []);
});

test("declared parts retain last origins, opaque replaced scalars and named stretch keys", () => {
  const opaque = {};
  opaque.self = opaque;
  const css = fact("GTK/Gtk.opacity", opaque);
  const last = fact("GTK/Gtk.opacity", 0, undefined, 3);
  const [row] = convertNativeStyles([css, fact("GTK/Widget.opacity", 0.6), last]);
  assert.equal(row.style.from, last.from);
  assert.equal(row.style.value.value, 0);
  const named = fact("GTK/TextTag.stretch", { toString: () => "extra-condensed", opaque });
  assert.deepEqual(only([named]).axes, [{ tag: "wdth", value: 62.5, origin: "explicit" }]);
  for (const value of [undefined, "unknown", false]) {
    assert.ok(convertNativeStyles([{ ...named, value }])[0].unresolvedStyle);
  }
});

test("registered values and bound declaration writes agree on real SDK inputs", () => {
  const dp = (value) => ({ value, unit: "dp" });
  const corners = Object.fromEntries(["topLeft", "topRight", "bottomRight", "bottomLeft"]
    .flatMap((corner, n) => [[corner + "X", dp(n)], [corner + "Y", dp(n + 1)]]));
  for (const [kind, input, index, value, unit] of [
    ["alignmentPosition", "Flutter/widgets.Image.alignment", 0, { x: { value: -1 }, y: { value: 1 } }],
    ["cornerClip", "Flutter/widgets.ClipRRect.borderRadius", 0, corners],
    ["flutterBlurRadius", "Flutter/painting.BoxDecoration.boxShadow", 2, 3, "dp"],
    ["flutterShadows", "Flutter/painting.TextStyle.shadows", undefined, [{ offset: { dx: 0, dy: 2 }, color: ink, blurSigma: 2 }], "dp"],
    ["attributedShadow", "iOS/UIKit.NSAttributedString.Key.shadow", undefined, { shadowOffset: { width: 2, height: 1 }, shadowColor: ink, shadowBlurRadius: 3 }, "dp"],
    ["cssShadows", "GTK/Gtk.text-shadow", undefined, [{ x: 0, y: 0, blur: 3 }], "px"],
    ["roundedClip", "macOS/SwiftUICore.View.cornerRadius(_:antialiased:)", 0, 3, "dp"],
    ["translate", "iOS/SwiftUICore.View.offset(x:y:)", 0, { x: dp(0), y: dp(-3) }],
  ]) {
    assert.equal(registeredValue(kind), true, kind);
    const write = (arg) => call({ reader: { op: "declaration", action: "write" }, value: { input, index, value: arg, unit } });
    assert.deepEqual(rustValue(kind, value, unit), write(value).style.value, input);
    for (const bad of [undefined, null, false]) {
      assert.equal(rustValue(kind, bad, unit), undefined, input);
      assert.equal(write(bad), null, input);
    }
  }
});

test("tint mode uses only the owning class and does not consume the tint argument", () => {
  const tint = fact("Android/R.attr.tint", ink);
  tint.from.self = tint.from;
  assert.equal(registeredValue("owner"), false);
  for (const [owner, mode] of [["ImageButton", "source-atop"], ["vector", "source-in"]]) {
    const rows = convertNativeStyles([{ ...tint, owner }]);
    assert.deepEqual(rows.map(({ style }) => [style.property, style.value]), [
      ["contentTintColor", { kind: "color", value: "#0001feff" }],
      ["contentTintMode", { kind: "keyword", value: mode }],
    ]);
    for (const row of rows) assert.equal(row.style.from, tint.from);
  }
  const opaque = { toString: () => "ImageView" };
  opaque.self = opaque;
  for (const owner of [undefined, null, false, opaque, "imageview", "source-in", "unknown"]) {
    const rows = convertNativeStyles([{ ...tint, owner }]);
    assert.equal(rows.length, 3);
    assert.equal(rows[0].style.value.value, "#0001feff");
    assert.equal(rows[1].style.property, "contentTintMode");
    assert.equal(rows[1].style.value.kind, "unresolved");
    assert.equal(rows[1].style.from, tint.from);
    assert.deepEqual(rows[2].properties, ["contentTintMode"]);
    assert.match(rows[2].unresolvedStyle.reason, /owning view class/);
  }
  const [wrong] = convertNativeStyles([{ ...tint, value: "vector", owner: "ImageView" }]);
  assert.ok(wrong.unresolvedStyle);
});

test("React Native text shadow keeps host order and joins only explicitly related sources", () => {
  const base = "ReactNative/TextStyle.textShadow";
  const color = fact(base + "Color", ink, undefined, 1);
  const offset = fact(base + "Offset", { width: -2, height: 0 }, "dp", 2);
  const radius = fact(base + "Radius", 3, "dp", 3);
  const parts = [radius, offset, color];
  const joined = source(10);
  joined.self = joined;
  const calls = [];
  const join = (origins) => { calls.push(origins); return joined; };
  assert.ok(convertNativeStyles(parts).every((row) => row.unresolvedStyle));
  const [row] = convertNativeStyles(parts, join);
  assert.equal(row.index, 2);
  assert.equal(row.style.from, joined);
  assert.equal(row.style.value.layers[0].blur.value, 3);
  parts.forEach((part, i) => assert.equal(calls[0][i], part.from));
  const same = parts.map((part) => ({ ...part, from: source(5) }));
  assert.equal(convertNativeStyles(same)[0].style.from, same[0].from);
  for (const invalid of [[...parts, color], [{ ...radius, unit: "px" }, offset, color]]) {
    assert.ok(convertNativeStyles(invalid, join).every((item) => item.unresolvedStyle));
  }
  assert.equal(calls.length, 1);
  for (const value of [undefined, null, [0, 0, 0, 256]]) {
    assert.ok(convertNativeStyles([radius, offset, { ...color, value }], join).every((item) => item.unresolvedStyle));
  }
  assert.equal(calls.length, 4);
  assert.ok(convertNativeStyles(parts, () => undefined).every((item) => item.unresolvedStyle));
});
