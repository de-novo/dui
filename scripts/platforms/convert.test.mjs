import { androidLayout } from "./android.mjs";
import assert from "node:assert/strict";
import test from "node:test";
import { execFileSync } from "node:child_process";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import matrix from "../../rules/support-matrix.v1.json" with { type: "json" };
import { inputWrites } from "../../adapters/native-map/style-facts.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { SAMPLES, samples } from "./native-samples.mjs";
import { readFileSync, readdirSync } from "node:fs";

const from = {
  syntax: "inline",
  text: "opacity: input",
  location: { file: "example.tsx", line: 1, column: 1, start: 0, end: 14 },
};
function fact(input, value, unit) {
  const [platform, path] = input.split("/");
  return { platform, path, value, unit, from };
}
const color = [0, 1, 254, 255];
const compose = { offset: { x: -2, y: 1 }, color, blurRadius: 5 };
const flutter = { offset: { dx: -2, dy: 1 }, color, blurSigma: 2.5 };
const gtk = { x: -2, y: 1, color, blur: 5 };
const attributed = {
  shadowOffset: { width: -2, height: 1 },
  shadowColor: color,
  shadowBlurRadius: 5,
};
const shadowFacts = {
  composeShadow: [compose, "px"],
  flutterShadows: [[flutter], "dp"],
  cssShadows: [[gtk], "px"],
  attributedShadow: [attributed, "dp"],
};
const shadowGroups = {
  androidShadow: [
    fact("Android/R.attr.shadowRadius", 5, "px"),
    fact("Android/R.attr.shadowColor", color),
    fact("Android/R.attr.shadowDx", -2, "px"),
    fact("Android/R.attr.shadowDy", 1, "px"),
  ],
  reactNativeShadow: [
    fact("ReactNative/TextStyle.textShadowOffset", { width: -2, height: 1 }, "dp"),
    fact("ReactNative/TextStyle.textShadowColor", color),
    fact("ReactNative/TextStyle.textShadowRadius", 5, "dp"),
  ],
  labelShadow: [
    fact("iOS/UIKit.UILabel.shadowOffset", { width: -2, height: 1 }, "dp"),
    fact("iOS/UIKit.UILabel.shadowColor", color),
  ],
};
function layer(unit) {
  return {
    x: { value: -2, unit },
    y: { value: 1, unit },
    blur: { value: 5, unit },
    color: "#0001feff",
  };
}
test("the registry names model properties once, sorted, with a reason for every gap", () => {
  assert(matrix.inputConverters.entries.includes("rules/input/native.v1.json"));
  const known = new Set(matrix.modelProperties.map((row) => row.property));
  const inputs = registry.entries.map((e) => e.input);
  assert.deepEqual(inputs, [...inputs].sort());
  assert.equal(new Set(inputs).size, inputs.length);
  for (const entry of registry.entries) {
    const properties = inputWrites(entry.input).map((w) => w.property);
    for (const property of properties) assert(known.has(property), entry.input + " " + property);
    if (entry.writes && entry.writes.length === 0) assert(entry.noEffect, entry.input);
  }
  const gaps = registry.unconverted.map((e) => e.input);
  assert.deepEqual(gaps, [...gaps].sort());
  for (const { input, reason } of registry.unconverted) {
    assert(Object.hasOwn(registry.reasons, reason), input);
    assert(!inputs.includes(input), input);
  }
  const gap = registry.unconverted[0];
  const [platform, ...path] = gap.input.split("/");
  const result = convertElement([{ platform, path: path.join("/"), value: 1, from }]);
  assert.equal(result.unresolvedStyle[0].reason, "Not converted: " + registry.reasons[gap.reason]);
});
test("every binding has a recorded sample, and the record is current", () => {
  const current = samples();
  assert.deepEqual(JSON.parse(readFileSync(SAMPLES, "utf8")), JSON.parse(JSON.stringify(current)));
  for (const entry of registry.entries) {
    const mine = current.filter((s) => s.input === entry.input);
    if (entry.part) continue;
    assert(mine.length, entry.input);
    if (entry.writes?.length !== 0) assert(mine.some((s) => s.style.length), entry.input);
  }
});
test("each linked native input changes an accepted value at a declared destination", () => {
  execFileSync("cargo", ["run", "--locked", "--quiet", "-p", "dui-native-map", "--example", "native-input-coverage", "--", process.execPath], {
    cwd: new URL("../../", import.meta.url),
    stdio: "inherit",
  });
});

test("GPUI direction leaves display at block and widths reserve an unpainted border until styled", () => {
  const direction = fact("GPUI/Style.flex_direction", "ColumnReverse");
  const widths = fact("GPUI/Style.border_widths", { left: { value: 7, unit: "px" } });
  const flex = fact("GPUI/Style.display", "Flex");
  const ink = fact("GPUI/Style.border_color", [8, 16, 32, 128]);
  const dashed = fact("GPUI/Style.border_style", "Dashed");
  const defaults = convertElement([direction, widths]);
  const values = (node) => Object.fromEntries(node.style.map(({ property, value }) => [property, value.value]));
  assert.deepEqual(defaults.unresolvedStyle, []);
  assert.deepEqual(values(defaults), {
    direction: "column-reverse", display: "block", borderLeftWidth: 7,
    borderStyle: "solid", borderColor: "#00000000", foregroundLayers: "border",
  });
  for (const order of [[direction, widths, flex, ink, dashed], [flex, dashed, ink, widths, direction]]) {
    const explicit = convertElement(order);
    assert.deepEqual(explicit.unresolvedStyle, []);
    assert.deepEqual(values(explicit), {
      ...values(defaults), display: "flex", pixelSnapping: "round", borderStyle: "dashed", borderColor: "#08102080",
    });
  }
});

test("shadow groups combine every field and reject a lone field", () => {
  for (const [kind, group] of Object.entries(shadowGroups)) {
    const expected = layer(group[0].unit);
    if (kind === "labelShadow") expected.blur.value = 0;
    assert.deepEqual(convertElement(group), {
      style: [{ property: "textShadow", from, value: { kind: "textShadows", layers: [expected] } }],
      unresolvedStyle: [],
    });
    for (const field of group) assert.equal(convertElement([field]).unresolvedStyle.length, 1);
  }
  for (const [kind, [value, unit]] of Object.entries(shadowFacts)) {
    const entry = registry.entries.find((e) => e.kind === kind);
    assert.deepEqual(convertElement([fact(entry.input, value, unit)]).style[0].value, {
      kind: "textShadows",
      layers: [layer(unit)],
    });
  }
});
test("shadow inputs keep paint order, current ink, zero blur and explicit clears", () => {
  const gtkInput = "GTK/Gtk.text-shadow";
  const flutterInput = "Flutter/painting.TextStyle.shadows";
  const { style, unresolvedStyle } = convertElement([
    fact(gtkInput, [gtk, { x: 0, y: 0, blur: 0 }], "px"),
    fact(flutterInput, [flutter, { ...flutter, color: [255, 0, 0, 32] }], "dp"),
    fact(flutterInput, [], "dp"),
    fact(gtkInput, [], "px"),
  ]);
  assert.deepEqual(unresolvedStyle, []);
  const zero = { value: 0, unit: "px" };
  assert.deepEqual(
    style.map((d) => d.value.layers),
    [
      [{ x: zero, y: zero, blur: zero }, layer("px")],
      [layer("dp"), { ...layer("dp"), color: "#ff000020" }],
      [],
      [],
    ],
  );
});
test("a malformed shadow layer keeps the entire fact unresolved", () => {
  const flutterInput = "Flutter/painting.TextStyle.shadows";
  const gtkInput = "GTK/Gtk.text-shadow";
  const composeInput = "Compose/androidx.compose.ui.text.TextStyle.shadow";
  const attributedInput = "iOS/UIKit.NSAttributedString.Key.shadow";
  const facts = [
    fact(attributedInput, attributed, "pt"),
    fact(attributedInput, { ...attributed, shadowColor: null }, "dp"),
    fact(attributedInput, { ...attributed, shadowOffset: { width: 0 } }, "dp"),
    fact(attributedInput, { ...attributed, shadowBlurRadius: -1 }, "dp"),
    fact(gtkInput, [gtk, { ...gtk, spread: 2 }], "px"),
    fact(gtkInput, [gtk, { ...gtk, blur: -1 }], "px"),
    fact(gtkInput, [gtk, { ...gtk, x: NaN }], "px"),
    fact(gtkInput, [gtk, { ...gtk, color: null }], "px"),
    fact(gtkInput, Array(33).fill(gtk), "px"),
    fact(gtkInput, "1px 1px red", "px"),
    fact(composeInput, null, "px"),
    fact(composeInput, { ...compose, offset: { x: 1 } }, "px"),
    fact(composeInput, { ...compose, blurRadius: Infinity }, "px"),
    fact(composeInput, compose, "dp"),
    fact(flutterInput, [flutter], "px"),
    fact(flutterInput, [{ ...flutter, blurSigma: "2" }], "dp"),
    fact(flutterInput, [{ ...flutter, blurSigma: Number.MAX_VALUE }], "dp"),
    fact(flutterInput, [{ ...flutter, color: [1, 2, 3, 256] }], "dp"),
    fact(flutterInput, [flutter, { ...flutter, offset: null }], "dp"),
  ];
  const { style, unresolvedStyle } = convertElement(facts);
  assert.deepEqual(style, []);
  assert.equal(unresolvedStyle.length, facts.length);
  for (const { reason, ...origin } of unresolvedStyle) {
    assert(reason);
    assert.deepEqual(origin, from);
  }
  assert.equal(
    convertElement([fact(gtkInput, Array(32).fill(gtk), "px")]).style[0].value.layers.length,
    32,
  );
});
test("text shadow groups preserve order and do not mix facts from different declarations", () => {
  const other = { ...from, location: { ...from.location, line: 2, start: 20, end: 34 } };
  const [offset, ink, blur] = shadowGroups.reactNativeShadow;
  const transparent = { ...ink, value: [1, 2, 3, 0] };
  const second = [transparent, { ...blur, value: 0 }, offset].map((f) => ({ ...f, from: other }));
  const { style, unresolvedStyle } = convertElement([
    blur,
    ink,
    offset,
    fact("ReactNative/ViewStyle.opacity", 0.5),
    ...second,
  ]);
  assert.deepEqual(unresolvedStyle, []);
  assert.deepEqual(
    style.map((s) => s.property),
    ["textShadow", "opacity", "textShadow"],
  );
  assert.deepEqual(style[0].from, from);
  assert.deepEqual(style[2].from, other);
  assert.deepEqual(style[2].value.layers, [
    { ...layer("dp"), blur: { value: 0, unit: "dp" }, color: "#01020300" },
  ]);
  for (const facts of [
    [offset, ink, { ...blur, from: other }],
    [offset, ink, ink, blur],
    [offset, ink, { ...blur, value: -1 }],
    [{ ...offset, value: { height: 1 } }, ink, blur],
    [{ ...offset, value: { width: 1, height: 2, z: 0 } }, ink, blur],
    [offset, { ...ink, unit: "dp" }, blur],
    [offset, ink, { ...blur, unit: "px" }],
    [offset, ink, ...shadowGroups.androidShadow.slice(0, 1)],
  ]) {
    const result = convertElement(facts);
    assert.deepEqual(result.style, []);
    assert.deepEqual(
      result.unresolvedStyle.map(({ reason, ...source }) => {
        assert.match(reason, /native text shadow/);
        return source;
      }),
      facts.map((f) => f.from),
    );
  }
});
test("a nil UILabel shadow color clears the label shadow without inventing a default offset", () => {
  const ink = fact("iOS/UIKit.UILabel.shadowColor", null);
  assert.deepEqual(convertElement([ink]), {
    style: [{ property: "textShadow", from, value: { kind: "textShadows", layers: [] } }],
    unresolvedStyle: [],
  });
  assert.equal(convertElement([{ ...ink, value: undefined }]).unresolvedStyle.length, 1);
});
// Each child of a stack starts in the first cell. Its own opening tag supplies both spans.
function frameCell(xml, index, file = "res/layout/main.xml") {
  const { index: offset } = [...xml.matchAll(/<TextView/g)][index];
  const prefix = xml.slice(0, offset);
  const start = Buffer.byteLength(prefix);
  const text = "<TextView";
  const location = {
    file, line: prefix.split("\n").length, column: offset - prefix.lastIndexOf("\n"),
    start, end: start + text.length,
  };
  return ["gridColumnStart", "gridRowStart"].map((property) => ({
    property, value: { kind: "number", value: 1 }, from: { syntax: "inline", text, location },
  }));
}

test("Android XML leaves unrelated children and a lone unaligned frame child in normal flow", () => {
  for (const [tag, count] of [["LinearLayout", 2], ["com.example.Container", 2], ["FrameLayout", 1]]) {
    const xml = `<${tag} xmlns:a="http://schemas.android.com/apk/res/android">${'<TextView a:alpha=".6"/>'.repeat(count)}</${tag}>`;
    const [parent, ...children] = androidLayout("layout.xml", xml);
    assert.equal(children.length, count);
    assert.equal(parent.style.some((d) => d.property.startsWith("grid") || d.value.value === "grid"), false);
    for (const child of children) {
      const expected = [["opacity", 0.6]];
      if (tag === "LinearLayout") expected.push(["alignSelf", "baseline"]);
      assert.deepEqual(child.style.map((d) => [d.property, d.value.value]), expected);
      assert.deepEqual(child.unresolvedStyle, []);
    }
  }
});

test("Android XML combines literal shadow attributes per element with byte-exact source", () => {
  const attrs = `a:shadowDy="1"
    a:shadowColor="#ff0001fe" a:alpha=".6" a:shadowDx="-2" a:shadowRadius="5"`;
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:text="거리" ${attrs}/>
  <TextView ${attrs.replace('Radius="5"', 'Radius="0"')}/>
  <TextView a:shadowDx="-2"/><TextView a:shadowColor="#000" a:shadowDy="1" a:shadowRadius="5"/>
</FrameLayout>`;
  const [, full, clear, first, second] = androidLayout("layout.xml", Buffer.from(xml));
  assert.deepEqual(full.unresolvedStyle, []);
  assert.deepEqual(
    full.style.map((s) => s.property),
    ["opacity", "textShadow", "gridColumnStart", "gridRowStart"],
  );
  assert.deepEqual(full.style.slice(2), frameCell(xml, 0, "layout.xml"));
  assert.deepEqual(clear.style.slice(2), frameCell(xml, 1, "layout.xml"));
  const shadow = full.style[1];
  assert.deepEqual(shadow.value, { kind: "textShadows", layers: [layer("px")] });
  const { text, location } = shadow.from;
  assert.equal(text, attrs);
  assert.equal(location.line, 2);
  assert.equal(location.column, xml.split("\n")[1].indexOf("a:shadowDy") + 1);
  assert.equal(Buffer.from(xml).subarray(location.start, location.end).toString(), attrs);
  assert.deepEqual(clear.style[1].value, { kind: "textShadows", layers: [] });
  assert.deepEqual(first.style, frameCell(xml, 2, "layout.xml"));
  assert.deepEqual(second.style, frameCell(xml, 3, "layout.xml"));
  assert.deepEqual([first.unresolvedStyle.length, second.unresolvedStyle.length], [1, 3]);
  for (const broken of ["-1", "5dp", "5px", "@dimen/blur", "#abc"]) {
    const [, bad] = androidLayout("layout.xml", xml.replace('Radius="5"', `Radius="${broken}"`));
    assert.deepEqual(
      bad.style.map((s) => s.property),
      ["opacity", "gridColumnStart", "gridRowStart"],
    );
    assert.deepEqual(bad.style.slice(1), frameCell(xml, 0, "layout.xml"));
    assert.equal(bad.unresolvedStyle.length, 4);
    assert.equal(bad.unresolvedStyle[3].text, `a:shadowRadius="${broken}"`);
  }
});
test("Flutter word spacing accepts signed logical pixels and keeps unknown units unresolved", () => {
  const input = "Flutter/painting.TextStyle.wordSpacing";
  const result = convertElement([fact(input, -2, "dp"), fact(input, 4, "sp")]);
  // The later value cannot be read, so it replaces the earlier one as unresolved.
  const reason = "Unresolved native style value or unit";
  assert.deepEqual(result.style, [
    { property: "wordSpacing", value: { kind: "length", unit: "dp", value: -2 }, from },
    { property: "wordSpacing", value: { kind: "unresolved", text: from.text, reason }, from },
  ]);
  assert.equal(result.unresolvedStyle.length, 1);
});

test("vector paint inputs convert platform constants, switches, dashes and drawing units", () => {
  const result = convertElement([
    fact("Android/R.attr.fillType", "evenOdd"),
    fact("Compose/androidx.compose.ui.graphics.vector.VectorPath.pathFillType", "NonZero"),
    fact("iOS/SwiftUICore.FillStyle.isEOFilled", true),
    fact("Flutter/dart:ui.Paint.isAntiAlias", false),
    fact("Android/R.attr.strokeWidth", 1.5),
    fact("Flutter/dart:ui.Paint.strokeWidth", 2, "dp"),
    fact("Android/R.attr.trimPathStart", 0.25),
    fact("macOS/QuartzCore.CAShapeLayer.strokeEnd", 1),
    fact("Android/R.attr.trimPathOffset", -0.5),
    fact("iOS/QuartzCore.CAShapeLayer.lineDashPattern", [4, 0], "dp"),
    fact("iOS/QuartzCore.CAShapeLayer.lineDashPattern", null),
  ]);
  assert.deepEqual(result.unresolvedStyle, []);
  assert.deepEqual(
    result.style.map(({ property, value }) => [property, value.dashes ?? value.value]),
    [
      ["fillRule", "evenodd"],
      ["fillRule", "nonzero"],
      ["fillRule", "evenodd"],
      ["edgeRendering", "crisp"],
      ["strokeWidth", 1.5],
      ["strokeWidth", 2],
      ["pathTrimStart", 0.25],
      ["pathTrimEnd", 1],
      ["pathTrimOffset", -0.5],
      ["strokeDashArray", [{ value: 4, unit: "dp" }, { value: 0, unit: "dp" }]],
      ["strokeDashArray", "none"],
    ],
  );
  assert.deepEqual(
    result.style.slice(4, 6).map(({ value }) => value.unit),
    ["px", "dp"],
  );
  const bad = [
    fact("Android/R.attr.fillType", "toString"),
    fact("Android/R.attr.fillType", "evenodd"),
    fact("Android/R.attr.strokeWidth", 1.5, "dp"),
    fact("Flutter/dart:ui.Paint.strokeWidth", 0, "dp"),
    fact("Android/R.attr.trimPathEnd", 1.5),
    fact("iOS/QuartzCore.CAShapeLayer.lineDashPattern", [0, 0], "dp"),
    fact("iOS/SwiftUICore.FillStyle.isEOFilled", 1),
  ];
  const unresolved = convertElement(bad);
  assert.deepEqual(unresolved.style, []);
  assert.equal(unresolved.unresolvedStyle.length, bad.length);
});

test("Android vector drawables read fill rules, switches and path numbers", () => {
  const xml = `<vector xmlns:a="http://schemas.android.com/apk/res/android">
 <path a:fillType="evenOdd" a:strokeLineCap="round" a:strokeWidth="2" a:trimPathEnd="0.5"
   a:fillColor="#102030" a:strokeLineJoin="@string/join"/>
 <bitmap a:antialias="false"/>
</vector>`;
  const [, path, bitmap] = androidLayout("res/drawable/check.xml", xml);
  assert.deepEqual(
    path.style.map(({ property, value }) => [property, value.value]),
    [
      ["fillRule", "evenodd"],
      ["strokeLineCap", "round"],
      ["strokeWidth", 2],
      ["pathTrimEnd", 0.5],
      ["fillPaint", "#102030ff"],
    ],
  );
  assert.equal(path.unresolvedStyle[0].text, 'a:strokeLineJoin="@string/join"');
  assert.deepEqual(bitmap.style[0].value, { kind: "keyword", value: "crisp" });
});

test("unsupported semantics, units and expressions stay unresolved with provenance", () => {
  const facts = [
    fact("Compose/androidx.compose.ui.graphics.Color.alpha", 0.3),
    fact("Android/R.attr.alpha", 1.01),
    fact("Flutter/widgets.SizedBox.width", 4),
    fact("ReactNative/ViewStyle.paddingTop", -1, "dp"),
    fact("ReactNative/ViewStyle.width", 4, "px"),
    fact("Qt/Item.opacity", "user.value"),
    fact("ReactNative/TextStyle.color", [1, 2, 3, 256]),
    fact("GPUI/Style.aspect_ratio", 0),
    fact("iOS/UIKit.UIView.alpha", NaN),
  ];
  const result = convertElement(facts);
  assert.deepEqual(result.style, []);
  assert.equal(result.unresolvedStyle.length, facts.length);
  for (const { reason, ...origin } of result.unresolvedStyle) {
    assert(reason);
    assert.deepEqual(origin, from);
  }
});
test("input order, signed margins, explicit units and zero are preserved", () => {
  const { style } = convertElement([
    fact("Android/R.attr.layout_marginStart", -8, "px"),
    fact("Compose/androidx.compose.ui.draw.AlphaKt.alpha", 0),
    fact("iOS/UIKit.UIView.alpha", 1),
  ]);
  assert.deepEqual(
    style.filter(({ property }) => property !== "clipShape").map((s) => s.value),
    [
      { kind: "length", value: -8, unit: "px" },
      { kind: "number", value: 0 },
      { kind: "number", value: 1 },
    ],
  );
});
test("reject malformed provenance", () => {
  assert.throws(
    () => convertElement([{ ...fact("Qt/Item.opacity", 1), from: {} }]),
    /Invalid native/,
  );
});

test("Android XML preserves namespaces, Unicode spans, resource gaps and element ownership", () => {
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android" xmlns:t="urn:tools" a:layout_width="48dp">
 <TextView a:text="한글 &amp; 📐" t:alpha="1" a:alpha="0.5"
   a:textSize="14sp" a:textColor="#80123456" a:background="@drawable/card"/>
</FrameLayout>`;
  const [root, child] = androidLayout("res/layout/main.xml", xml);
  assert.equal(root.parent, null);
  assert.deepEqual(root.style[0].value, { kind: "length", value: 48, unit: "dp" });
  assert.equal(child.parent, 0);
  assert.equal(child.attributes["urn:tools alpha"], "1");
  assert.deepEqual(
    child.style.map((d) => d.value),
    [
      { kind: "number", value: 0.5 },
      { kind: "length", value: 14, unit: "sp" },
      { kind: "color", value: "#12345680" },
    ],
  );
  assert.equal(child.unresolvedStyle[0].text, 'a:background="@drawable/card"');
  for (const {
    from: { text, location: l },
  } of child.style) {
    assert.equal(Buffer.from(xml).subarray(l.start, l.end).toString(), text);
    assert.equal(
      Array.from(xml.split("\n")[l.line - 1])
        .slice(l.column - 1)
        .join("")
        .startsWith(text),
      true,
    );
  }
});
test("only a framework multiple-choice indicator selects the box on checked text", () => {
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
    <CheckedTextView a:checkMark="?android:attr/listChoiceIndicatorMultiple" a:checked="true" a:checkMarkTint="#80345678"/>
    <CheckedTextView a:checkMark="?attr/listChoiceIndicatorMultiple" a:checked="true"/>
    <CheckedTextView a:checkMark="@drawable/own" a:checked="true"/>
    <CheckedTextView a:checked="true" a:checkMarkTint="#abcdef"/>
  </FrameLayout>`;
  const [, box, local, other, bare] = androidLayout("res/layout/choices.xml", xml);
  assert.equal(box.control.variant, "multiple-choice");
  assert.deepEqual(box.control.state, ["checked"]);
  const [mark] = box.control.parts;
  assert.equal(mark.part, "mark");
  assert.equal(mark.style[0].property, "contentTintColor");
  assert.equal(mark.style[0].value.value, "#34567880");
  assert.equal(mark.style[0].from.text, 'a:checkMarkTint="#80345678"');
  // Choosing the framework shape does not resolve the app's theme drawable.
  assert.equal(box.parts[0].unresolvedStyle[0].text, 'a:checkMark="?android:attr/listChoiceIndicatorMultiple"');
  for (const row of [local, other, bare]) assert.equal(row.control.variant, "checked-text");
});

test("Android XML rejects DTDs and malformed markup", () => {
  for (const xml of ['<!DOCTYPE node [<!ENTITY value "test">]><node/>', "<node>"])
    assert.throws(() => androidLayout("test.xml", xml));
});

test("platform fixtures: converted values, values that stay unresolved and compound inputs", () => {
  const directory = new URL("../../fixtures/native-styles/", import.meta.url);
  const files = readdirSync(directory).filter((name) => name !== "samples.json");
  assert(files.length > 0);
  for (const file of files) {
    const { cases } = JSON.parse(readFileSync(new URL(file, directory), "utf8"));
    for (const { name, facts, style, unresolved } of cases) {
      const result = convertElement(facts.map(({ input, value, unit }) => fact(input, value, unit)));
      assert.deepEqual(
        result.style.map(({ property, value }) => ({ property, value })),
        style,
        file + ": " + name,
      );
      assert.equal(result.unresolvedStyle.length, unresolved, file + ": " + name);
    }
  }
});

test("Android XML ranks shorthand attributes by documented precedence, not source order", () => {
  const xml = `<LinearLayout xmlns:a="http://schemas.android.com/apk/res/android"
  a:paddingTop="2dp" a:padding="8dp" a:paddingStart="4dp">
  <TextView a:layout_marginStart="1dp" a:layout_marginHorizontal="2dp" a:textStyle="bold"
    a:fontFamily="sans-serif-medium" a:rotation="15" a:scaleX="2" a:scaleY="2" a:translationX="4dp"/>
  <TextView a:padding="@dimen/gutter" a:paddingTop="3dp" a:rotation="15" a:scaleX="2"/>
</LinearLayout>`;
  const [root, text, gap] = androidLayout("res/layout/main.xml", xml);
  assert.deepEqual(root.unresolvedStyle, []);
  const winner = (element, property) =>
    element.style.filter((d) => d.property === property).at(-1)?.value;
  assert.deepEqual(winner(root, "paddingTop"), { kind: "length", value: 8, unit: "dp" });
  assert.deepEqual(winner(root, "paddingStart"), { kind: "length", value: 4, unit: "dp" });
  assert.deepEqual(winner(root, "paddingEnd"), { kind: "length", value: 8, unit: "dp" });
  // marginStart and marginHorizontal have no documented order, so both stay unresolved.
  assert.equal(winner(text, "marginStart"), undefined);
  assert.deepEqual(winner(text, "marginEnd"), { kind: "length", value: 2, unit: "dp" });
  assert.deepEqual(winner(text, "fontFamily"), { kind: "keyword", value: "sans-serif-medium" });
  assert.deepEqual(winner(text, "transform"), {
    kind: "transforms",
    operations: [
      { scale: { x: 2, y: 2 } },
      { rotate: { degrees: 15 } },
      { translate: { x: { value: 4, unit: "dp" }, y: { value: 0, unit: "px" } } },
    ],
  });
  assert(text.unresolvedStyle.some((u) => u.text === 'a:layout_marginStart="1dp"'));
  // An unresolved `padding` outranks paddingTop. A view scales before it rotates, as
  // `RenderProperties` documents, so a non-uniform scale is exact too.
  assert.equal(winner(gap, "paddingTop"), undefined);
  assert.deepEqual(winner(gap, "transform").operations, [{ scale: { x: 2, y: 1 } }, { rotate: { degrees: 15 } }]);
  assert.equal(gap.unresolvedStyle.length, 2);
});

const winnerOf = (element, property) =>
  element.style.filter((d) => d.property === property).at(-1)?.value;
const keyword = (value) => ({ kind: "keyword", value });

test("Android XML sizes include padding, once per element, even with an unresolved size", () => {
  // R.attr.padding: "A view's size will include its padding."
  const xml = `<LinearLayout xmlns:a="http://schemas.android.com/apk/res/android"
  a:layout_width="100dp" a:layout_height="40dp" a:padding="16dp">
  <TextView a:layout_width="@dimen/w" a:layout_height="wrap_content" a:padding="4dp"/>
</LinearLayout>`;
  const [root, text] = androidLayout("res/layout/main.xml", xml);
  assert.deepEqual(root.unresolvedStyle, []);
  assert.deepEqual(
    root.style.filter((d) => d.property === "boxSizing").map((d) => d.value),
    [keyword("border-box")],
  );
  assert.deepEqual(winnerOf(text, "boxSizing"), keyword("border-box"));
  assert.equal(winnerOf(text, "width"), undefined);
  assert.equal(text.unresolvedStyle.length, 1);
});

test("Android XML reports assessed gaps and accepts inert constants", () => {
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:paddingLeft="16dp" a:visibility="visible"/>
  <TextView a:lineSpacingMultiplier="1.5" a:lineSpacingExtra="2dp"/>
</FrameLayout>`;
  const [, gap, spacing] = androidLayout("res/layout/main.xml", xml);
  assert.deepEqual(gap.style, frameCell(xml, 0));
  assert.deepEqual(
    gap.unresolvedStyle.map((u) => [u.text, u.reason]),
    [['a:paddingLeft="16dp"', "It names a physical side, and the facts do not include the text direction"]],
  );
  // Line pitch is extra + multiplier × font height.
  assert.deepEqual(spacing.unresolvedStyle, []);
  assert.deepEqual(winnerOf(spacing, "lineHeightMultiple"), { kind: "number", value: 1.5 });
  assert.deepEqual(winnerOf(spacing, "lineSpacing"), { kind: "length", value: 2, unit: "dp" });
});

test("Android XML lineHeight overrides lineSpacingExtra", () => {
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:lineSpacingExtra="8dp" a:lineHeight="24sp"/>
  <TextView a:lineSpacingExtra="8dp" a:lineHeight="@dimen/line"/>
</FrameLayout>`;
  const [, fixed, unresolved] = androidLayout("res/layout/main.xml", xml);
  assert.deepEqual(fixed.unresolvedStyle, []);
  assert.deepEqual(
    fixed.style.map((d) => [d.property, d.value.value]),
    [
      ["lineHeight", 24],
      ["lineHeightMode", "between"],
      ["gridColumnStart", 1],
      ["gridRowStart", 1],
    ],
  );
  assert.deepEqual(fixed.style.slice(2), frameCell(xml, 0));
  assert.deepEqual(unresolved.style, frameCell(xml, 1));
  assert.deepEqual(
    unresolved.unresolvedStyle.map((u) => u.text).sort(),
    ['a:lineHeight="@dimen/line"', 'a:lineSpacingExtra="8dp"'],
  );
});

test("Android XML tint mode defaults by owner: SRC_ATOP for ImageView, SRC_IN for drawables", () => {
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <ImageView a:tint="#80ff0000"/>
  <ImageView a:tint="#80ff0000" a:tintMode="src_in"/>
  <com.example.Badge a:tint="#80ff0000"/>
</FrameLayout>`;
  const [, image, explicit, custom] = androidLayout("res/layout/main.xml", xml);
  assert.deepEqual(winnerOf(image, "contentTintMode"), keyword("source-atop"));
  assert.deepEqual(winnerOf(explicit, "contentTintMode"), keyword("source-in"));
  assert.deepEqual([image.unresolvedStyle, explicit.unresolvedStyle], [[], []]);
  // An owner the registry does not list keeps the colour and leaves the mode unresolved.
  assert.deepEqual(winnerOf(custom, "contentTintColor"), { kind: "color", value: "#ff000080" });
  assert.equal(winnerOf(custom, "contentTintMode").kind, "unresolved");
  assert.equal(custom.unresolvedStyle.length, 1);
  const vector = `<vector xmlns:a="http://schemas.android.com/apk/res/android" a:tint="#80ff0000"/>`;
  assert.deepEqual(winnerOf(androidLayout("res/drawable/v.xml", vector)[0], "contentTintMode"),
    keyword("source-in"));
});

test("Android XML start and middle ellipses depend on the line limit", () => {
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <TextView a:ellipsize="middle" a:maxLines="2"/>
  <TextView a:ellipsize="middle" a:maxLines="@integer/lines"/>
  <TextView a:ellipsize="end" a:maxLines="2"/>
</FrameLayout>`;
  const [, two, unknown, end] = androidLayout("res/layout/main.xml", xml);
  assert.deepEqual(winnerOf(two, "inlineTruncation"), keyword("clip"));
  assert.equal(winnerOf(two, "truncationPosition"), undefined);
  assert.equal(winnerOf(unknown, "inlineTruncation"), undefined);
  assert.equal(unknown.unresolvedStyle.length, 2);
  assert.deepEqual(winnerOf(end, "truncationPosition"), keyword("end"));
});

test("Android XML ignores a negative margin shorthand instead of letting it win", () => {
  // MarginLayoutParams applies layout_margin only when it is >= 0.
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <View a:layout_margin="-8dp" a:layout_marginTop="4dp"/>
</FrameLayout>`;
  const [, view] = androidLayout("res/layout/main.xml", xml);
  assert(!view.style.some((d) => d.value.value === -8));
  assert.equal(winnerOf(view, "marginTop"), undefined);
});

test("Android XML keeps an unresolved pivot as unresolved, not the centre", () => {
  const xml = `<FrameLayout xmlns:a="http://schemas.android.com/apk/res/android">
  <View a:rotation="30" a:transformPivotX="@dimen/pivot" a:transformPivotY="4dp"/>
</FrameLayout>`;
  const [, view] = androidLayout("res/layout/main.xml", xml);
  assert.equal(winnerOf(view, "transformOriginX").kind, "unresolved");
  assert.deepEqual(winnerOf(view, "transformOriginY"), { kind: "length", value: 4, unit: "dp" });
  assert.equal(view.unresolvedStyle.length, 1);
});

test("view transform parts from separate declarations combine into one list", () => {
  const second = { ...from, location: { ...from.location, line: 2, start: 20, end: 34 } };
  const { style, unresolvedStyle } = convertElement([
    fact("Qt/Item.rotation", 30),
    { ...fact("Qt/Item.scale", 2), from: second },
    { ...fact("Qt/Item.rotation", 45), from: second },
  ]);
  assert.deepEqual(unresolvedStyle, []);
  assert.deepEqual(style, [
    {
      property: "transform",
      from: second,
      value: { kind: "transforms", operations: [{ scale: { x: 2, y: 2 } }, { rotate: { degrees: 45 } }] },
    },
  ]);
});
