import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const widget = (type, given) => ({ type: `material.${type}`, arguments: given });
const data = (given) => widget("ThemeData", given);
const app = (theme, home) => widget("MaterialApp", { theme, home });
/** The innermost control of an app, and every reason that is still open. */
function shown(root) {
  const open = [];
  let control;
  const visit = (node) => {
    open.push(...(node.unresolvedStyle ?? []).map(({ reason }) => reason));
    control = node.control ?? control;
    for (const child of node.children ?? []) visit(child);
  };
  visit(controlTree({ platform: "flutter", ...root, location }, () => ({})));
  return { size: control.size, numbers: control.numbers, open };
}
const density = (step) => ({ "density-horizontal": step, "density-vertical": step });

test("a widget takes from the theme of the app what it does not say itself", () => {
  const theme = data({ visualDensity: "VisualDensity.compact", listTileTheme: widget("ListTileThemeData", { dense: true }) });
  assert.deepEqual(shown(app(theme, widget("ListTile", { title: "One" }))), { size: "dense", numbers: density(-2), open: [] });
  const said = widget("ListTile", { title: "One", dense: false, visualDensity: widget("VisualDensity", { horizontal: 0, vertical: 1 }) });
  assert.deepEqual(shown(app(theme, said)), { size: undefined, numbers: { "density-horizontal": 0, "density-vertical": 1 }, open: [] });
});

test("the nearest theme wins, and a copy keeps what it does not change", () => {
  const theme = data({ visualDensity: "VisualDensity.compact" });
  const within = (inner) => app(theme, widget("Theme", { data: inner, child: widget("Checkbox", { value: true }) }));
  assert.equal(shown(within(data({}))).numbers, undefined);
  assert.deepEqual(shown(within(widget("ThemeData.copyWith", {}))).numbers, density(-2));
  assert.deepEqual(shown(within(widget("ThemeData.copyWith", { visualDensity: "VisualDensity.comfortable" }))).numbers, density(-1));
});

test("the theme of a kind of widget replaces the one around it, and a merged one adds to it", () => {
  const tile = widget("ListTile", { title: "One" });
  const themes = (name) => widget("ListTileTheme", { dense: true, child: widget(name, { visualDensity: "VisualDensity.compact", child: tile }) });
  assert.deepEqual(shown(themes("ListTileTheme")), { size: undefined, numbers: density(-2), open: [] });
  assert.deepEqual(shown(themes("ListTileTheme.merge")), { size: "dense", numbers: density(-2), open: [] });
  // `dense` goes on to the theme of the app, the density of the tiles does not.
  const theme = data({ listTileTheme: widget("ListTileThemeData", { dense: true, visualDensity: "VisualDensity.compact" }) });
  assert.deepEqual(shown(app(theme, widget("ListTileTheme", { child: tile }))), { size: "dense", numbers: undefined, open: [] });
});

test("a style or a decoration holds what the theme says, and its own words are stronger", () => {
  const style = (step) => ({ style: widget("ButtonStyle", { visualDensity: `VisualDensity.${step}` }) });
  const themed = (button) => widget("FilledButtonTheme", { data: widget("FilledButtonThemeData", style("compact")), child: button });
  assert.deepEqual(shown(themed(widget("FilledButton", { child: "OK" }))).numbers, density(-2));
  assert.deepEqual(shown(themed(widget("FilledButton", { child: "OK", ...style("comfortable") }))).numbers, density(-1));
  const theme = data({ inputDecorationTheme: widget("InputDecorationThemeData", { isDense: true, floatingLabelBehavior: "FloatingLabelBehavior.never" }) });
  const field = (decoration) => app(theme, widget("TextField", { decoration: widget("InputDecoration", decoration) }));
  assert.deepEqual(shown(field({ labelText: "Name" })), { size: "dense", numbers: { "label-raised": 0 }, open: [] });
  assert.deepEqual(shown(field({ isDense: false, floatingLabelBehavior: "FloatingLabelBehavior.always" })), { size: undefined, numbers: { "label-raised": 1 }, open: [] });
});

test("the platform that the theme names decides its density", () => {
  const box = widget("Checkbox", { value: false });
  assert.deepEqual(shown(app(data({ platform: "TargetPlatform.windows" }), box)).numbers, density(-2));
  assert.deepEqual(shown(app(data({ platform: "TargetPlatform.windows", visualDensity: "VisualDensity.standard" }), box)).numbers, undefined);
  assert.deepEqual(shown(app(data({ platform: "TargetPlatform.android", visualDensity: "VisualDensity.adaptivePlatformDensity" }), box)), { size: undefined, numbers: undefined, open: [] });
  // Without the platform the adaptive density is not known.
  assert.deepEqual(shown(app(data({ visualDensity: "VisualDensity.adaptivePlatformDensity" }), box)).open, ["The argument visualDensity of material.Checkbox is not a known part of the control"]);
});

test("the dark theme counts only when the app asks for it", () => {
  const themes = { theme: data({}), darkTheme: data({ visualDensity: "VisualDensity.compact" }), home: widget("Radio", { value: 1 }) };
  assert.deepEqual(shown(widget("MaterialApp", { ...themes, themeMode: "ThemeMode.dark" })).numbers, density(-2));
  assert.deepEqual(shown(widget("MaterialApp", { ...themes, themeMode: "ThemeMode.light" })), { size: undefined, numbers: undefined, open: [] });
  assert.deepEqual(shown(widget("MaterialApp", themes)).open, ["The argument darkTheme of material.MaterialApp is not converted"]);
});

test("a theme says which of its facts no table explains", () => {
  assert.deepEqual(shown(app(data({ useMaterial3: true }), widget("Radio", { value: 1 }))).open, []);
  assert.deepEqual(shown(app(data({ useMaterial3: false }), widget("Radio", { value: 1 }))).open, ["What theme.useMaterial3 does to material.MaterialApp is not converted"]);
});
