import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "a.swift", line: 1, column: 1 };
const item = (given) => ({ type: "AppKit.NSMenuItem", arguments: given });
const palette = (type, given) => item({ title: "Color", submenu: { type, arguments: given } });
const menu = (...items) => controlTree({ platform: "macos", location, type: "AppKit.NSMenu", arguments: { items } });

test("NSMenu.palette: a swatch of each color stands in the place of the item", () => {
  const { control, children } = menu(item({ title: "Cut" }), palette("AppKit.NSMenu.palette", { colors: ["#FF0000", "#0000ff"] }));
  assert.equal(control.numbers, undefined);
  assert.equal(children[1].control.kind, "menu-palette");
  const colors = children[1].children.map(({ control: { kind }, style }) => [kind, style[0].property, style[0].value.value]);
  assert.deepEqual(colors, [["menu-swatch", "accentColor", "#ff0000"], ["menu-swatch", "accentColor", "#0000ff"]]);
});

test("NSMenu.presentationStyle: a menu in the style of a palette is a row of its items", () => {
  const image = { type: "AppKit.NSImage", arguments: { systemSymbolName: "star" } };
  const { control, children } = menu(palette("AppKit.NSMenu", { presentationStyle: "palette", items: [item({ image, state: "on" }), item({ image })] }));
  assert.equal(control.numbers, undefined);
  assert.equal(children[0].control.kind, "menu-palette");
  assert.deepEqual(children[0].children.map(({ control: { kind, state } }) => [kind, state]), [["menu-swatch", ["checked"]], ["menu-swatch", undefined]]);
});

test("NSMenuItem.submenu: the menu keeps a column for the arrows", () => {
  assert.deepEqual(menu(palette("AppKit.NSMenu", { items: [item({ title: "Red" })] })).control.numbers, { "submenu-column": 1 });
});
