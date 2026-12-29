// Fonts of UIKit beside what UIKit itself resolves (scripts/platforms/apple-fonts.mjs), in
// fixtures/native-fonts/ios.json: by name, by the attributes and traits of a descriptor, and in
// the sizes that follow the reader's text size.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const read = (path) => JSON.parse(readFileSync(new URL(`../../${path}`, import.meta.url), "utf8"));
const { cases, metrics } = read("fixtures/native-fonts/ios.json");
const { traits, silent } = read("rules/input/native-values/apple-font-traits.v1.json");

const dp = (value) => ({ value, unit: "dp" });
const plain = (args) => Object.fromEntries(Object.entries(args).map(([name, value]) => [name, value !== null && typeof value === "object" && "unit" in value ? value : { value }]));
const api = (name, args = {}) => ({ api: name, args: plain(args) });
const font = (name, args) => api(`UIKit.UIFont.${name}`, args);
const descriptor = (name, args) => api(`UIKit.UIFontDescriptor.${name}`, args);
const symbolic = (...names) => names.map((name) => ({ api: `UIKit.UIFontDescriptor.SymbolicTraits.${name}` }));

const fonts = {
  "HelveticaNeue-Bold": { family: "Helvetica Neue", weight: "bold" },
  HelveticaNeue: { family: "Helvetica Neue" },
  Georgia: { family: "Georgia" },
  "Helvetica Neue Bold Italic": { family: "Helvetica Neue", weight: "bold", italic: true },
};
const screen = { contentSize: "large", displayScale: 3, fonts };
const from = { syntax: "inline", text: "font", location: { file: "test", line: 1, column: 1, start: 0, end: 4 } };
const convert = (value, environment = screen, path = "UIKit.UILabel.font") => convertElement([{ platform: "iOS", path, value, environment, from }]);
const styleOf = (value, environment) => {
  const { style, unresolvedStyle } = convert(value, environment);
  assert.deepEqual(unresolvedStyle, []);
  return Object.fromEntries(style.map((one) => [one.property, one.value]));
};
const reasonOf = (value, environment) => convert(value, environment).unresolvedStyle[0].reason;

const system = font("systemFont(ofSize:)", { fontSize: dp(20) });
const of = (self, size = 0) => font("init(descriptor:size:)", { descriptor: self, pointSize: dp(size) });
const bold = descriptor("init(name:size:)", { name: "HelveticaNeue-Bold", size: dp(20) });
const regular = descriptor("init(name:size:)", { name: "HelveticaNeue", size: dp(20) });
const larger = api("CoreFoundation.CGAffineTransform.init(scaleX:y:)", { scaleX: 1.5, y: 1.5 });
const attributed = (attributes, size = 20) => of(descriptor("init(fontAttributes:)", { fontAttributes: plain(attributes) }), size);
const helvetica = (more) => attributed({ family: "Helvetica Neue", ...more });
const added = (attributes) => of(descriptor("addingAttributes(_:)", { self: system, attributes: plain(attributes) }));
const withTraits = (self, ...names) => of(descriptor("withSymbolicTraits(_:)", { self, symbolicTraits: symbolic(...names) }));
const setting = (type, selector) => [plain({ type, selector })];

const GIVEN = {
  name: font("init(name:size:)", { name: "HelveticaNeue-Bold", size: dp(20) }),
  "descriptor by name": of(descriptor("init(name:size:)", { name: "HelveticaNeue-Bold", size: dp(24) })),
  "descriptor by matrix": font("init(descriptor:size:)", { descriptor: descriptor("init(name:matrix:)", { name: "HelveticaNeue", matrix: larger }), pointSize: dp(30) }),
  "with a matrix": of(descriptor("withMatrix(_:)", { self: system, matrix: larger })),
  family: helvetica({}),
  "no attributes": attributed({}),
  "name attribute": attributed({ name: "HelveticaNeue-Bold" }),
  face: helvetica({ face: "Bold Italic" }),
  size: attributed({ size: 31, family: "Georgia" }, 0),
  weight: helvetica({ traits: plain({ weight: 0.4 }) }),
  slant: helvetica({ traits: plain({ slant: 0.1 }) }),
  symbolic: helvetica({ traits: plain({ symbolic: symbolic("traitBold") }) }),
  "text style": attributed({ textStyle: "headline" }),
  features: helvetica({ featureSettings: setting(6, 1) }),
  fallbacks: helvetica({ cascadeList: [descriptor("init(name:size:)", { name: "Georgia", size: dp(20) })] }),
  matrix: of(descriptor("init(fontAttributes:)", { fontAttributes: plain({ family: "Helvetica Neue", size: 20, matrix: larger }) })),
  "system weight": added({ traits: plain({ weight: "semibold" }) }),
  "system width": added({ traits: plain({ width: -0.2 }) }),
  "system slant": added({ traits: plain({ slant: 0.1 }) }),
  "system features": added({ featureSettings: setting(6, 0) }),
  "system family": of(descriptor("withFamily(_:)", { self: system, newFamily: "Georgia" })),
  "other family": of(descriptor("withFamily(_:)", { self: bold, newFamily: "Georgia" })),
  "system face": of(descriptor("withFace(_:)", { self: system, newFace: "Bold" })),
  bold: withTraits(regular, "traitBold"),
  "bold and italic": withTraits(regular, "traitBold", "traitItalic"),
  "traits of a bold font": withTraits(bold, "traitItalic"),
};
const WEIGHTS = { ultraLight: 100, thin: 200, light: 300, regular: 400, medium: 500, semibold: 600, bold: 700, heavy: 800, black: 900 };
const FAMILIES = { ".AppleSystemUIFont": "system-ui", "Helvetica Neue": "Helvetica Neue" };
// UIKit keeps the size and grows the glyphs with the matrix; the model has the size of the glyphs.
const GROWN = new Set(["descriptor by matrix", "with a matrix", "matrix"]);

test("a font is the one that UIKit resolves", () => {
  assert.deepEqual(Object.keys(GIVEN).sort(), Object.keys(cases).sort());
  for (const [name, value] of Object.entries(GIVEN)) {
    const measured = cases[name];
    const style = styleOf(value);
    const family = FAMILIES[measured.family] ?? measured.family;
    assert.equal(style.fontFamily.value, name === "fallbacks" ? '"Helvetica Neue", Georgia' : family, name);
    assert.equal(style.fontSize.value, measured.size * (GROWN.has(name) ? 1.5 : 1), name);
    assert.equal(style.fontWeight?.value ?? 400, WEIGHTS[measured.weight], name);
    assert.equal(style.fontStyle?.value ?? "normal", measured.italic ? "italic" : "normal", name);
    assert.equal(style.fontVariationAxes?.axes[0].value, measured.wdth, name);
  }
  const { features, family, "system features": digits, "system width": condensed } = cases;
  assert.ok(features.advance < family.advance && digits.advance > cases["system slant"].advance && condensed.advance < digits.advance);
  assert.deepEqual(styleOf(GIVEN.features).fontFeatures.settings, [{ tag: "pnum", value: 1 }]);
  assert.deepEqual(styleOf(GIVEN["system features"]).fontFeatures.settings, [{ tag: "tnum", value: 1 }]);
  for (const name of GROWN) assert.ok(Math.abs(cases[name].advance / (name === "with a matrix" ? cases["system slant"] : family).advance - 1.5) < 1e-3, name);
});

const TRAITS = { bold: "traitBold", condensed: "traitCondensed", italic: "traitItalic", mono: "traitMonoSpace", none: undefined };
const lookOf = (value) => {
  const { fontWeight, fontStyle, fontFamily, fontVariationAxes } = styleOf(value);
  const weight = Object.keys(WEIGHTS).find((name) => WEIGHTS[name] === (fontWeight?.value ?? 400));
  return [weight, fontStyle?.value === "italic" && "italic", fontVariationAxes && "semiCondensed", fontFamily.value === "ui-monospace" && "mono"].filter(Boolean).join(" ");
};

test("traits make of a system font what UIKit makes of it", () => {
  for (const [base, sets] of Object.entries(traits)) {
    const self = Object.hasOwn(WEIGHTS, base)
      ? font("systemFont(ofSize:weight:)", { fontSize: dp(20), weight: base })
      : font("preferredFont(forTextStyle:)", { style: base });
    for (const [set, look] of Object.entries(sets)) {
      const names = set.split(" ").map((name) => TRAITS[name]).filter(Boolean);
      assert.equal(lookOf(withTraits(self, ...names)), look, `${base} ${set}`);
    }
    for (const name of silent) assert.equal(lookOf(withTraits(self, name)), sets.none, `${base} ${name}`);
  }
});

test("a size that follows the reader's text size is the one of UIFontMetrics", () => {
  for (const [name, measured] of Object.entries(metrics)) {
    const [style, contentSize] = name.split(" ");
    const environment = { ...screen, contentSize };
    const self = api("UIKit.UIFontMetrics.init(forTextStyle:)", { textStyle: style });
    const sizes = (call, given, more = {}) => styleOf(api(`UIKit.UIFontMetrics.${call}`, { self, font: given, ...more }), environment).fontSize.value;
    const georgia = (size) => font("init(name:size:)", { name: "Georgia", size: dp(size) });
    assert.deepEqual([11, 15.5, 24].map((size) => sizes("scaledFont(for:)", georgia(size))), measured.fonts, name);
    assert.equal(sizes("scaledFont(for:maximumPointSize:)", font("systemFont(ofSize:)", { fontSize: dp(15) }), { maximumPointSize: dp(20) }), measured.most, name);
    [10, 17, 34.5].forEach((size, at) => {
      const calls = [api("UIKit.UIFontMetrics.scaledValue(for:)", { self, value: dp(size) }), api("SwiftUICore.ScaledMetric.init(wrappedValue:relativeTo:)", { wrappedValue: dp(size), textStyle: style })];
      for (const value of calls.slice(0, style.endsWith("1") || style.startsWith("extra") ? 1 : 2)) {
        const [{ value: length }] = convert(value, environment, "UIKit.NSParagraphStyle.paragraphSpacing").style;
        assert.ok(Math.abs(length.value - measured.values[at]) < 1e-6, `${name} ${size}: ${length.value}`);
      }
    });
  }
});

test("a font that only the font files or the screen know says so", () => {
  assert.match(reasonOf(GIVEN.name, {}), /environment: fonts, which does not name HelveticaNeue-Bold/);
  assert.match(reasonOf(helvetica({ face: "Thin" })), /does not name Helvetica Neue Thin/);
  assert.match(reasonOf(helvetica({ fixedAdvance: 18 })), /the width of each glyph/);
  assert.match(reasonOf(helvetica({ matrix: api("CoreFoundation.CGAffineTransform.init(scaleX:y:)", { scaleX: 2, y: 1 }) })), /no matrix for the glyphs/);
  assert.match(reasonOf(helvetica({ featureSettings: setting(6, 9) })), /no OpenType feature/);
  assert.match(reasonOf(withTraits(regular, "traitCondensed")), /widths of a font family/);
  const metric = api("UIKit.UIFontMetrics.scaledFont(for:)", { self: api("UIKit.UIFontMetrics.init(forTextStyle:)", { textStyle: "body" }), font: system });
  assert.match(reasonOf(metric, {}), /environment: contentSize/);
});

const phone = read("rules/controls/measured/uikit-phone.v1.json");
const catalyst = read("rules/controls/measured/uikit.v1.json");
const face = read("rules/input/native-values/apple-system-font.v1.json");
const device = { ...screen, system: phone.system };
const systemAt = (size) => ({ pointSize: dp(size), design: { value: "default" } });

test("the measured system face agrees with the independent UIKit font readings", () => {
  const sizes = new Set();
  for (const { parts } of Object.values(phone.cases)) {
    const actual = parts?.font;
    if (actual?.family !== ".AppleSystemUIFont" || actual.weight !== 0) continue;
    const style = styleOf(systemAt(actual.pointSize), device);
    const extent = face.metrics.find(({ pointSize }) => pointSize === actual.pointSize);
    assert.ok(Math.abs(actual.ascender - extent.ascender) < 0.0001);
    assert.ok(Math.abs(actual.descender - extent.descender) < 0.0001);
    assert.equal(style.fontAscentOverride.value * actual.pointSize, extent.ascender);
    assert.equal(style.fontDescentOverride.value * actual.pointSize, -extent.descender);
    sizes.add(actual.pointSize);
  }
  assert.deepEqual([...sizes].sort(), [15, 17, 18]);
});

test("SwiftUI title leading keeps the baseline distance exactly once at the resolved size", () => {
  const title = api("SwiftUICore.Font.title");
  for (const [variant, distance] of [["standard", 34], ["tight", 32], ["loose", 36]]) {
    const given = api("SwiftUICore.Font.leading(_:)", { self: title, leading: variant });
    const { style, unresolvedStyle } = convert(given, device, "SwiftUICore.View.font(_:)");
    assert.deepEqual(unresolvedStyle, []);
    const values = Object.fromEntries(style.map(({ property, value }) => [property, value.value]));
    const extent = (values.fontAscentOverride + values.fontDescentOverride) * values.fontSize;
    assert.equal(extent, 33.4140625);
    assert.ok(Math.abs(extent + values.fontLeading - distance) < 0.0001);
  }
  const explicit = styleOf({ ...systemAt(28), leading: dp(5) }, device);
  assert.equal(explicit.fontLeading.value, 5);
  assert.equal(explicit.fontAscentOverride.value, 1950 / 2048);
  const override = styleOf({ ...systemAt(28), ascentOverride: { value: 0.8 } }, device);
  assert.equal(override.fontAscentOverride.value, 0.8);
  assert.equal(override.fontDescentOverride, undefined);
});

test("only the measured runtime, regular system face and sizes take the overrides", () => {
  for (const other of [undefined, catalyst.system, { ...phone.system, catalyst: true },
    { ...phone.system, os: "unknown" }, { ...phone.system, idiom: "pad" }]) {
    assert.deepEqual(styleOf(system, { ...screen, system: other }), styleOf(system));
  }
  for (const given of [
    systemAt(21), { pointSize: dp(28) }, { pointSize: dp(28), familyName: { value: "Helvetica Neue" } },
    { ...systemAt(28), weight: { value: "bold" } }, { ...systemAt(28), italic: { value: true } },
    { ...systemAt(28), design: { value: "serif" } }, { ...systemAt(28), width: { value: "expanded" } },
  ]) assert.deepEqual(styleOf(given, device), styleOf(given));
  assert.equal(styleOf(system, device).fontDescentOverride.value, 494 / 2048);
});
