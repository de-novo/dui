import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { controlTree } from "./controls.mjs";
import { colorsOf } from "./look-colors.mjs";
import { tonalScheme } from "./tonal-colors.mjs";

const read = (path) => JSON.parse(readFileSync(new URL(`../../${path}`, import.meta.url), "utf8"));
const location = { file: "app", line: 1, column: 1 };
const widget = (type, given) => ({ type: `material.${type}`, arguments: given });
const data = (given) => widget("ThemeData", given);
const app = (more, home = widget("Switch", { value: true })) => widget("MaterialApp", { ...more, home });
const seeded = (seedColor, more) => widget("ColorScheme.fromSeed", { seedColor, ...more });

/** Every control of an app in the order of its tree, and every reason that is still open. */
function shown(root, platform = "flutter") {
  const [controls, open] = [[], []];
  const visit = (node) => {
    open.push(...(node.unresolvedStyle ?? []).map(({ reason }) => reason));
    if (node.control) controls.push(node.control);
    for (const child of node.children ?? []) visit(child);
  };
  visit(controlTree({ platform, ...root, location }, () => ({})));
  return { controls, open };
}
const first = (root) => shown(root).controls[0];

test("a seed color makes the schemes that Material's own library makes", () => {
  const { tonal } = read("rules/input/theme-colors.v1.json");
  const { cases } = read("fixtures/tonal-schemes.json");
  let near = 0;
  for (const { seed, style, scheme, colors } of cases) {
    const bytes = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
    const made = tonalScheme(bytes(seed), { style, scheme }, tonal);
    assert.deepEqual(Object.keys(made).sort(), Object.keys(colors).concat("surfaceTint").sort());
    for (const [role, value] of Object.entries(colors)) {
      const apart = Math.max(...bytes(value).map((byte, index) => Math.abs(byte - made[role][index])));
      assert.ok(apart <= 1, `${seed} ${style} ${scheme} ${role}: ${value} and ${made[role]}`);
      near += apart;
    }
  }
  // A few colors are one step of 255 away, where the library rounds before the last step.
  assert.ok(near < cases.length, `${near} colors are not the same`);
});

test("a control has the colors of the theme that its look uses, for each scheme apart", () => {
  const light = data({ colorScheme: widget("ColorScheme.light", { primary: "#c00000" }) });
  const dark = data({ colorScheme: widget("ColorScheme.dark", { primary: "#80FF80" }) });
  const { controls, open } = shown(app({ theme: light, darkTheme: dark }));
  assert.deepEqual(open, []);
  const [{ colors, scheme }] = controls;
  assert.equal(scheme, undefined);
  assert.deepEqual(colors.primary, { light: "#c00000", dark: "#80ff80" });
  // api.flutter.dev ColorScheme.primaryContainer: "If unset, defaults to primary".
  assert.deepEqual(colors.primaryContainer, colors.primary);
  assert.deepEqual(colors.surface, { light: "#ffffff", dark: "#121212" });
  assert.equal(colors.tertiary, undefined);
  assert.deepEqual(new Set(Object.keys(colors)), colorsOf("flutter", "switch"));
});

test("a theme without another one decides the scheme, and so does the mode of the app", () => {
  const red = data({ colorSchemeSeed: "#ff0000" });
  const night = data({ colorSchemeSeed: "#ff0000", brightness: "Brightness.dark" });
  assert.equal(first(app({ theme: red })).scheme, "light");
  assert.equal(first(app({ theme: red, themeMode: "ThemeMode.system" })).scheme, "light");
  assert.equal(first(app({ theme: night })).scheme, "dark");
  const both = first(app({ theme: red, darkTheme: night, themeMode: "ThemeMode.dark" }));
  assert.equal(both.scheme, "dark");
  assert.deepEqual(Object.keys(both.colors.primary), ["dark"]);
  // A theme that sets no color keeps those of the look.
  const plain = first(app({ theme: data({}) }));
  assert.deepEqual([plain.scheme, plain.colors], ["light", undefined]);
});

test("the nearest theme wins, and a copy keeps the colors that it does not change", () => {
  const outer = data({ colorScheme: seeded("#0000ff") });
  const within = (inner) => first(app({ theme: outer }, widget("Theme", { data: inner, child: widget("Switch", { value: true }) }))).colors;
  const around = first(app({ theme: outer })).colors;
  const changed = widget("ThemeData.copyWith", { colorScheme: widget("ColorScheme.copyWith", { primary: "#123456" }) });
  assert.deepEqual(within(changed), { ...around, primary: { light: "#123456" } });
  assert.deepEqual(within(widget("ThemeData.copyWith", {})), around);
  assert.equal(within(data({})), undefined);
});

test("the parts that a control makes of its content have the colors around it", () => {
  const theme = data({ colorScheme: widget("ColorScheme.light", { onSurface: "#c00000" }) });
  const toggles = widget("ToggleButtons", { children: ["A", "B"], isSelected: [true, false] });
  const segments = shown(app({ theme }, toggles)).controls.filter(({ kind }) => kind === "segment");
  assert.deepEqual(segments.map(({ colors }) => colors.onSurface), Array(2).fill({ light: "#c00000" }));
});

test("a scheme that is not known stays open", () => {
  const open = (scheme) => shown(app({ theme: data({ colorScheme: scheme }) }));
  for (const scheme of [
    seeded("Theme.of(context).primaryColor"),
    seeded("#ff0000", { contrastLevel: 0.5 }),
    seeded("#ff0000", { dynamicSchemeVariant: "DynamicSchemeVariant.content" }),
    widget("ColorScheme.light", { primary: "$brand" }),
    widget("ColorScheme.fromSwatch", {}),
  ]) {
    const { controls, open: reasons } = open(scheme);
    assert.equal(controls[0].colors, undefined);
    assert.deepEqual(reasons, ["What theme.colorScheme does to material.MaterialApp is not converted"]);
  }
});

test("a Compose theme changes the baseline colors, and the nearest one wins", () => {
  const compose = (type, given) => ({ type, arguments: given });
  const button = compose("Button", { content: ["OK"] });
  const theme = (colorScheme, content = button) => compose("MaterialTheme", { ...(colorScheme ? { colorScheme } : {}), content });
  const made = (name, given) => compose(`androidx.compose.material3.${name}`, given);
  const of = (root) => shown(root, "compose");
  const red = made("darkColorScheme", { primary: "#ff8080" });
  const { controls, open } = of(theme(red));
  assert.deepEqual([controls[0].scheme, controls[0].colors, open], ["dark", { primary: { dark: "#ff8080" } }, []]);
  assert.deepEqual(of(theme(red, theme(undefined))).controls[0].colors, { primary: { dark: "#ff8080" } });
  const copy = made("ColorScheme.copy", { onPrimary: "#000000" });
  assert.deepEqual(of(theme(red, theme(copy))).controls[0].colors, { onPrimary: { dark: "#000000" }, primary: { dark: "#ff8080" } });
  // The palette of the wallpaper is known to the device only.
  const wallpaper = of(theme(made("dynamicLightColorScheme", {})));
  assert.equal(wallpaper.controls[0].colors, undefined);
  assert.deepEqual(wallpaper.open, ["What colorScheme does to MaterialTheme is not converted"]);
});

const cupertino = (type, given) => ({ type: `cupertino.${type}`, arguments: given });
const cupertinoData = (given) => cupertino("CupertinoThemeData", given);
const slider = cupertino("CupertinoSlider", { value: 0.5 });
const inCupertino = (theme, child = slider) => cupertino("CupertinoApp", { ...(theme ? { theme: cupertinoData(theme) } : {}), home: child });

test("a Cupertino widget has the colors of the CupertinoTheme around it", () => {
  const { controls: [plain] } = shown(inCupertino());
  assert.equal(plain.colors, undefined);
  assert.equal(plain.scheme, undefined);
  const { controls: [own], open } = shown(inCupertino({ primaryColor: "#2e7d32" }));
  assert.deepEqual([own.colors, own.scheme, open], [{ tint: { light: "#2e7d32", dark: "#2e7d32" } }, undefined, []]);
  // A named color of iOS is another one in each scheme.
  assert.deepEqual(first(inCupertino({ primaryColor: "CupertinoColors.activeGreen" })).colors.tint, { light: "#34c759", dark: "#30d158" });
  const dynamic = cupertino("CupertinoDynamicColor.withBrightness", { color: "#112233", darkColor: "#445566" });
  const dark = first(inCupertino({ brightness: "Brightness.dark", primaryColor: dynamic }));
  assert.deepEqual([dark.scheme, dark.colors.tint], ["dark", { dark: "#445566" }]);
  // The nearest theme counts, and one without a color goes back to the usual one.
  const nested = (data) => first(inCupertino({ primaryColor: "#2e7d32" }, cupertino("CupertinoTheme", { data, child: slider })));
  assert.equal(nested(cupertinoData({})).colors, undefined);
  assert.equal(nested(cupertino("CupertinoThemeData.copyWith", { barBackgroundColor: "#ffffff" })).colors.tint.light, "#2e7d32");
});

test("what a theme says that cannot be read stays open", () => {
  const { controls, open } = shown(inCupertino({ primaryColor: "someColor()", textTheme: cupertino("CupertinoTextThemeData", {}) }));
  assert.equal(controls[0].colors, undefined);
  assert.ok(open.some((reason) => reason.includes("primaryColor")) && open.some((reason) => reason.includes("textTheme")), open.join("; "));
});

test("a Cupertino widget in a Material app takes the colors of that app", () => {
  // api.flutter.dev MaterialBasedCupertinoThemeData: what the override leaves out comes from the ThemeData.
  assert.deepEqual(first(app({}, slider)).colors.tint, { light: "#6750a4" });
  const theme = (more) => data({ colorScheme: widget("ColorScheme.dark", { primary: "#80ff80" }), ...more });
  assert.deepEqual(first(app({ theme: theme() }, slider)).colors.tint, { dark: "#80ff80" });
  const override = theme({ cupertinoOverrideTheme: cupertinoData({ primaryColor: "#aa0000" }) });
  const { controls: [found], open } = shown(app({ theme: override }, slider));
  assert.deepEqual([found.colors.tint, open], [{ dark: "#aa0000" }, []]);
  // A second Theme keeps the Cupertino theme that is around it.
  assert.deepEqual(first(app({ theme: theme() }, widget("Theme", { data: data({}), child: slider }))).colors.tint, { dark: "#80ff80" });
  // A scheme that cannot be read is no reason to take the usual one.
  assert.equal(first(app({ theme: data({ colorScheme: widget("ColorScheme.of", {}) }) }, slider)).colors, undefined);
});

test("a Material widget in a Cupertino app takes its colors from the primary color", () => {
  const button = widget("FilledButton", { child: "Go" });
  const { colors, scheme } = first(inCupertino({ primaryColor: "#2e7d32" }, button));
  assert.deepEqual([scheme, colors.primary, colors.onPrimary], ["light", { light: "#2e7d32" }, { light: "#ffffff" }]);
  const themed = widget("Theme", { data: data({ colorScheme: widget("ColorScheme.light", { primary: "#c00000" }) }), child: button });
  assert.deepEqual(first(inCupertino({ primaryColor: "#2e7d32" }, themed)).colors.primary, { light: "#c00000" });
});

test("a Cupertino switch is green unless it or its theme asks for the primary color", () => {
  const flip = (given) => cupertino("CupertinoSwitch", { value: true, ...given });
  const at = (given, theme) => first(inCupertino({ primaryColor: "#2e7d32", ...theme }, flip(given))).variant;
  assert.equal(at({}), undefined);
  assert.equal(at({ applyTheme: true }), "themed");
  assert.equal(at({}, { applyThemeToAll: true }), "themed");
  assert.equal(at({ applyTheme: false }, { applyThemeToAll: true }), undefined);
});

test("an adaptive widget is the Cupertino one where the theme names an Apple platform", () => {
  const on = (platform, home) => shown(app({ theme: data({ platform }) }, home));
  const radio = widget("Radio.adaptive", { value: 1, groupValue: 1, useCupertinoCheckmarkStyle: true });
  const { controls: [mark], open } = on("TargetPlatform.iOS", radio);
  assert.deepEqual([mark.look, mark.variant, open], ["cupertino", "checkmark", []]);
  const material = on("TargetPlatform.android", radio);
  assert.deepEqual([material.controls[0].look, material.controls[0].variant, material.open], ["flutter", undefined, []]);
  // Without a platform nobody knows which of the two it is.
  assert.ok(shown(app({}, radio)).open.some((reason) => reason.includes("useCupertinoCheckmarkStyle")));
  const flip = on("TargetPlatform.macOS", widget("Switch.adaptive", { value: true, applyCupertinoTheme: true }));
  assert.deepEqual([flip.controls[0].variant, flip.controls[0].colors.tint, flip.open], ["themed", { light: "#6750a4" }, []]);
  const tile = on("TargetPlatform.iOS", widget("SwitchListTile.adaptive", { title: "Wi-Fi", value: true, applyCupertinoTheme: true }));
  assert.deepEqual(tile.controls.map(({ look, kind, variant }) => [look, kind, variant]), [["flutter", "list-row", undefined], ["cupertino", "switch", "themed"]]);
});
