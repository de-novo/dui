import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "main.dart", line: 1, column: 1, start: 0, end: 1 };
const widget = (type, args = {}, more = {}) => ({ type, arguments: args, ...more });
const fact = (path, value, unit) => ({ platform: "Flutter", path, value, ...(unit && { unit }), from: { syntax: "inline", text: path, location } });
const icon = widget("widgets.Icon", { icon: "Icons.home" });

/** How each icon of a widget tree is colored: by the look of a theme, by its own color, or by what is around it. */
function icons(root) {
  const found = [];
  const visit = ({ symbol, control, style = [], children = [] }) => {
    if (symbol) found.push(control ? [control.look, control.kind, control.scheme].filter(Boolean).join("/") : (style.findLast(({ property }) => property === "color")?.value.value ?? "around"));
    children.forEach(visit);
  };
  visit(controlTree({ platform: "flutter", ...root, location }, convertElement));
  return found;
}

test("an icon without a color has that of the app's icon theme, whatever the text around it has", () => {
  const theme = "flutter/theme-icon";
  assert.deepEqual(icons(icon), [theme]);
  assert.deepEqual(icons(widget("material.Card", { child: icon })), [theme]);
  assert.deepEqual(icons(widget("material.Stepper", { steps: [widget("material.Step", { title: "One", content: icon })] })), [theme]);
  assert.deepEqual(icons(widget("material.MaterialApp", { theme: widget("material.ThemeData.dark"), home: icon })), [`${theme}/dark`]);
});

test("a control that has an icon theme of its own colors the icons in it", () => {
  assert.deepEqual(icons(widget("material.IconButton", { icon })), ["around"]);
  assert.deepEqual(icons(widget("material.ListTile", { leading: icon, title: "One" })), ["around"]);
  assert.deepEqual(icons(widget("material.ToggleButtons", { children: [icon], isSelected: [true] })), ["around"]);
});

test("a control can color the icons in some of its places only", () => {
  const at = (type, name) => icons(widget(type, { [name]: icon }));
  assert.deepEqual([at("material.AlertDialog", "icon"), at("material.AlertDialog", "content")].flat(), ["around", "flutter/theme-icon"]);
  assert.deepEqual([at("material.AppBar", "leading"), at("material.AppBar", "bottom")].flat(), ["around", "flutter/theme-icon"]);
  assert.deepEqual(icons(widget("material.ExpansionTile", { title: icon, children: [icon] })).sort(), ["around", "flutter/theme-icon"]);
});

test("a loose icon of a Cupertino app has its primary color", () => {
  assert.deepEqual(icons(widget("cupertino.CupertinoApp", { home: icon })), ["cupertino/theme-icon"]);
  assert.deepEqual(icons(widget("cupertino.CupertinoApp", { home: widget("cupertino.CupertinoButton", { child: icon }) })), ["around"]);
  const red = widget("cupertino.CupertinoThemeData", { primaryColor: [255, 0, 0, 255] });
  const root = controlTree({ platform: "flutter", ...widget("cupertino.CupertinoApp", { theme: red, home: icon }), location }, convertElement);
  assert.deepEqual(root.children[0].control.colors, { tint: { light: "#ff0000", dark: "#ff0000" } });
});

test("an icon theme is for the icons in it and not for the texts", () => {
  const color = [1, 2, 3, 255];
  const child = widget("widgets.Row", { children: [icon, "One"] });
  for (const given of [widget("widgets.IconTheme", { child }, { facts: [fact("widgets.IconThemeData.color", color)] }), widget("widgets.IconTheme", { data: widget("widgets.IconThemeData", { color }), child })]) {
    assert.deepEqual(icons(given), ["#010203ff"]);
    const { style, unresolvedStyle } = controlTree({ platform: "flutter", ...given, location }, convertElement);
    assert.deepEqual([style, unresolvedStyle], [undefined, undefined]);
  }
  assert.deepEqual(icons(widget("widgets.IconTheme", { child: { ...icon, facts: [fact("widgets.Icon.color", [255, 0, 0, 255])] } }, { facts: [fact("widgets.IconThemeData.color", color)] })), ["#ff0000ff"]);
});

test("an icon theme without a color is black, and a merged one keeps the color around it", () => {
  const size = [fact("widgets.IconThemeData.size", 40, "dp")];
  assert.deepEqual(icons(widget("widgets.IconTheme", { child: icon }, { facts: size })), ["#000000ff"]);
  assert.deepEqual(icons(widget("widgets.IconTheme.merge", { child: icon }, { facts: size })), ["flutter/theme-icon"]);
});

test("the icon theme of the app's theme reaches every loose icon", () => {
  const iconTheme = widget("widgets.IconThemeData", { color: [9, 9, 9, 255], size: 30 });
  const app = (home) => widget("material.MaterialApp", { theme: widget("material.ThemeData", { iconTheme }), home });
  assert.deepEqual(icons(app(widget("material.Card", { child: icon }))), ["#090909ff"]);
  assert.deepEqual(icons(app(widget("material.IconButton", { icon }))), ["around"]);
  const root = controlTree({ platform: "flutter", ...app(icon), location }, convertElement);
  assert.deepEqual(root.children[0].style.findLast(({ property }) => property === "fontSize").value, { kind: "length", value: 30, unit: "dp" });
});

test("the chip's avatar icon inherits its own theme independently of the avatar box", () => {
  const size = (value) => ({ value, unit: "dp" });
  const theme = (value) => fact("material.Chip.iconTheme", value);
  const app = fact("material.ChipThemeData.iconTheme", { size: size(15) });
  const chip = (avatar, ...facts) => controlTree({ platform: "flutter", location, ...widget("material.Chip", { avatar, label: "A" }, { facts }) }, convertElement);
  const valueOf = (node, property) => node.style.findLast((item) => item.property === property)?.value.value;
  const glyph = (tree) => tree.children.find((node) => node.symbol);
  const em = (tree) => valueOf(glyph(tree), "fontSize");
  assert.equal(em(chip(icon)), 18);
  assert.equal(em(chip(icon, app)), 15);
  const colored = theme({ color: { value: [192, 64, 32, 255] } });
  for (const facts of [[app, colored], [colored, app]]) {
    const tree = chip(icon, ...facts);
    assert.equal(em(tree), 18);
    assert.equal(valueOf(glyph(tree), "color"), "#c04020ff");
  }
  const small = theme({ size: size(12) });
  assert.equal(em(chip(icon, small)), 12);
  assert.equal(em(chip({ ...icon, facts: [fact("widgets.Icon.size", 24, "dp")] }, small)), 24);
  const box = fact("material.Chip.avatarBoxConstraints", { minWidth: size(28), maxWidth: size(28), minHeight: size(28), maxHeight: size(28) });
  const tree = chip(icon, small, box);
  assert.equal(em(tree), 12);
  const parts = tree.control.parts.filter(({ part }) => part === "avatar");
  assert.equal(parts.length, 1);
  assert.equal(valueOf(parts[0], "minWidth"), 28);
  assert.equal(valueOf(parts[0], "fontSize"), undefined);
  assert.equal(chip(undefined, small).control.slots.avatar, undefined);
  assert.equal(valueOf(controlTree({ platform: "flutter", ...icon, location }, convertElement), "fontSize"), 24);
});

test("an input chip needs an action as well as permission to invoke it", () => {
  const chip = (args) => controlTree({ platform: "flutter", location, ...widget("material.InputChip", { avatar: icon, label: "A", ...args }) }, convertElement).control;
  const state = (args) => chip(args).state ?? [];
  assert.equal(chip({}).numbers["no-action"], 1);
  assert.equal(chip({ isEnabled: false }).numbers?.["no-action"], undefined);
  assert.equal(chip({ onDeleted: true }).numbers?.["no-action"], undefined);
  assert.deepEqual(state({}), ["disabled"]);
  assert.deepEqual(state({ isEnabled: true, onPressed: null, onDeleted: null }), ["disabled"]);
  for (const callback of ["onSelected", "onPressed", "onDeleted"]) {
    assert.deepEqual(state({ [callback]: true }), []);
    assert.deepEqual(state({ [callback]: true, isEnabled: false }), ["disabled"]);
  }
  assert.deepEqual(state({ onPressed: null, onDeleted: true }), []);
});
