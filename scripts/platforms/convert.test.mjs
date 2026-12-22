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
test("every binding produces a schema-valid declaration for a model concept", () => {
  assert(matrix.inputConverters.entries.includes("rules/input/native.v1.json"));
  for (const { input, kind, property } of registry.entries) {
    const length = ["dimension", "signedDimension", "dp", "signedDp"].includes(kind);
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
          value: length
            ? { kind: "length", unit: "dp", value: 0.5 }
            : kind === "rgba"
              ? { kind: "color", value: "#0001feff" }
              : { kind: "number", value: 0.5 },
        },
      ],
      input,
    );
    assert(matrix.modelProperties.some((row) => row.property === property));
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
