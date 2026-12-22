import { androidLayout } from "./android.mjs";
import assert from "node:assert/strict";
import test from "node:test";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import matrix from "../../rules/support-matrix.v1.json" with { type: "json" };
import { convertElement } from "./convert.mjs";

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
test("every binding produces a schema-valid declaration for a model concept", () => {
  assert(matrix.inputConverters.entries.includes("rules/input/native.v1.json"));
  for (const { input, kind, property, values } of registry.entries) {
    assert(matrix.modelProperties.some((row) => row.property === property));
    if (Object.hasOwn(shadowGroups, kind)) {
      const group = shadowGroups[kind];
      const field = group.find((f) => f.platform + "/" + f.path === input);
      assert(field, input);
      assert.equal(property, "textShadow");
      const expected = layer(group[0].unit);
      if (kind === "labelShadow") expected.blur.value = 0;
      assert.deepEqual(convertElement(group), {
        style: [{ property, from, value: { kind: "textShadows", layers: [expected] } }],
        unresolvedStyle: [],
      });
      assert.equal(convertElement([field]).unresolvedStyle.length, 1);
      continue;
    }
    if (Object.hasOwn(shadowFacts, kind)) {
      const [value, unit] = shadowFacts[kind];
      assert.equal(property, "textShadow");
      assert.deepEqual(convertElement([fact(input, value, unit)]), {
        style: [{ property, from, value: { kind: "textShadows", layers: [layer(unit)] } }],
        unresolvedStyle: [],
      });
      continue;
    }
    if (kind === "keyword" || kind === "dashes") {
      const cases = values
        ? Object.entries(values).map(([name, value]) => [
            name === "true" || (name !== "false" && name),
            { kind, value },
          ])
        : [[[0.5], { kind: "dashPattern", dashes: [{ value: 0.5, unit: "dp" }] }]];
      for (const [raw, value] of cases) {
        assert.deepEqual(
          convertElement([fact(input, raw, values ? undefined : "dp")]),
          { style: [{ property, from, value }], unresolvedStyle: [] },
          input,
        );
      }
      continue;
    }
    const length = ["dimension", "signedDimension", "dp", "signedDp", "positiveDp"].includes(kind);
    const { style, unresolvedStyle } = convertElement([
      fact(input, kind === "rgba" ? [0, 1, 254, 255] : 0.5, length ? "dp" : undefined),
    ]);
    assert.deepEqual(unresolvedStyle, [], input);
    assert.deepEqual(
      style,
      [
        {
          property,
          from,
          value: length || kind === "userUnits"
            ? { kind: "length", unit: length ? "dp" : "px", value: 0.5 }
            : kind === "rgba"
              ? { kind: "color", value: "#0001feff" }
              : { kind: "number", value: 0.5 },
        },
      ],
      input,
    );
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
    ["opacity", "textShadow"],
  );
  const shadow = full.style[1];
  assert.deepEqual(shadow.value, { kind: "textShadows", layers: [layer("px")] });
  const { text, location } = shadow.from;
  assert.equal(text, attrs);
  assert.equal(location.line, 2);
  assert.equal(location.column, xml.split("\n")[1].indexOf("a:shadowDy") + 1);
  assert.equal(Buffer.from(xml).subarray(location.start, location.end).toString(), attrs);
  assert.deepEqual(clear.style[1].value, { kind: "textShadows", layers: [] });
  assert.deepEqual([first.style.length, second.style.length], [0, 0]);
  assert.deepEqual([first.unresolvedStyle.length, second.unresolvedStyle.length], [1, 3]);
  for (const broken of ["-1", "5dp", "5px", "@dimen/blur", "#abc"]) {
    const [, bad] = androidLayout("layout.xml", xml.replace('Radius="5"', `Radius="${broken}"`));
    assert.deepEqual(
      bad.style.map((s) => s.property),
      ["opacity"],
    );
    assert.equal(bad.unresolvedStyle.length, 4);
    assert.equal(bad.unresolvedStyle[3].text, `a:shadowRadius="${broken}"`);
  }
});
test("Flutter word spacing accepts signed logical pixels and keeps unknown units unresolved", () => {
  const input = "Flutter/painting.TextStyle.wordSpacing";
  const result = convertElement([fact(input, -2, "dp"), fact(input, 4, "sp")]);
  assert.deepEqual(result.style, [
    { property: "wordSpacing", value: { kind: "length", unit: "dp", value: -2 }, from },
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
    style.map((s) => s.value),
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
test("Android XML rejects DTDs and malformed markup", () => {
  for (const xml of ['<!DOCTYPE node [<!ENTITY value "test">]><node/>', "<node>"])
    assert.throws(() => androidLayout("test.xml", xml));
});
