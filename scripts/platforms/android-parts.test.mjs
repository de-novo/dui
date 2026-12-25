import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertWidget } from "./input-proofs.mjs";

const convert = (type, args = {}, more = {}) => convertWidget("android", { type, arguments: args, ...more });
const text = (value) => ({ type: "TextView", arguments: { text: value } });
const item = (args) => ({ type: "MenuItem", arguments: args });
const clock = (args) => convert("TextClock", { is24HourFormat: false, time: "2026-12-24T09:05:07", ...args });
const written = (node) => node.slots?.text?.[0] ?? node.open;

test("an included layout stands in the place of its element", () => {
  assert.equal(convert("include", { layout: text("Hi") }).tag, "TextView");
  assert.deepEqual(convert("include", { layout: "@layout/row" }).open, ["The views in the layout of include are not among the facts"]);
  // A stub shows nothing until it is inflated.
  assert.equal(convert("ViewStub", { layout: text("Hi") }).style.display, "none");
  assert.equal(convert("ViewStub", { layout: text("Hi"), isInflated: true }).tag, "TextView");
});

test("an include gives its place only with both of its lengths", async () => {
  const { withLayout } = await import("../../adapters/native-map/included-layouts.mjs");
  const { changeRules } = await import("../../adapters/native-map/content-rules.mjs");
  const root = { type: "FrameLayout", arguments: { layout_width: 10, layout_height: 20, layout_margin: 4, padding: 2 } };
  const at = (args) => withLayout(changeRules("android").layouts, { type: "include", arguments: { layout: root, ...args } }, (type) => type).arguments;
  assert.deepEqual(at({ layout_width: 50, layout_gravity: "end" }), root.arguments);
  assert.deepEqual(at({ layout_width: 50, layout_height: 60, visibility: "gone" }), { padding: 2, layout_width: 50, layout_height: 60, visibility: "gone" });
});

test("a text clock writes the time in the format of the clock of the device", () => {
  assert.equal(written(clock({})), "9:05 AM");
  assert.equal(written(clock({ is24HourFormat: true })), "09:05");
  assert.equal(written(clock({ format12Hour: "EEEE, d. MMMM yyyy 'at' h:mm a" })), "Thursday, 24. December 2026 at 9:05 AM");
  assert.equal(written(clock({ format12Hour: "MM/dd/yy KK''kk" })), "12/24/26 09'09");
  // A format that the app has taken away leaves the place to the other one.
  assert.equal(written(clock({ format12Hour: null, format24Hour: "HH.mm.ss" })), "09.05.07");
  assert.equal(written(clock({ time: "2026-12-24T23:30:00Z", timeZone: "Asia/Seoul", format12Hour: "E h:mm" })), "Fri 8:30");
});

test("a text clock says which fact it needs", () => {
  assert.match(written(convert("TextClock", {}))[0], /the time on show/);
  assert.match(written(convert("TextClock", { time: "2026-12-24T09:05:07" }))[0], /24-hour clock/);
  assert.match(written(clock({ timeZone: "Asia/Seoul" }))[0], /the instant on show/);
  assert.match(written(clock({ format12Hour: "h:mm z" }))[0], /name of the time zone/);
});

test("a chronometer starts at zero", () => {
  assert.equal(written(convert("Chronometer", {})), "00:00");
  assert.equal(written(convert("Chronometer", { elapsed: 3725, format: "Run %s of %s" })), "Run 1:02:05 of %s");
  assert.equal(written(convert("Chronometer", { elapsed: -65 })), "\u221201:05");
});

const menu = [item({ title: "Search mail", titleCondensed: "Search", showAsAction: "ifRoom" }), item({ title: "Edit", icon: "e", showAsAction: "always" }), item({ title: "Gone", visible: false }), item({ title: "Settings", icon: "s" })];

test("a bar shows the items that it has room for, and a button for the others", () => {
  const shown = (args) => convert("android.widget.Toolbar", { menu, ...args }).slots?.actions?.map(({ control, slots }) => [control.kind, slots?.label?.[0] ?? slots?.icon?.[0]]);
  assert.deepEqual(shown({ shownActions: 1 }), [["toolbar-button", "Search"], ["toolbar-button", "e"], ["menu-button", undefined]]);
  assert.deepEqual(shown({ shownActions: 0 }), [["toolbar-button", "e"], ["menu-button", undefined]]);
  assert.match(convert("android.widget.Toolbar", { menu }).open[0], /shownActions/);
});

test("the items of a bar stand in their order", () => {
  const items = [item({ title: "B", showAsAction: "always", orderInCategory: 2 }), item({ title: "A", showAsAction: "always", orderInCategory: 1 })];
  assert.deepEqual(convert("android.widget.Toolbar", { menu: items }).slots.actions.map(({ slots }) => slots.label[0]), ["A", "B"]);
});

test("the open menu of a bar has the whole titles without pictures", () => {
  const [, button] = convert("android.widget.Toolbar", { menu, shownActions: 0, isOverflowMenuShowing: true }).slots.actions;
  const [list] = button.content[0].content;
  assert.deepEqual(list.content.map(({ slots }) => slots), [{ label: ["Search mail"] }, { label: ["Settings"] }]);
});

test("the view of an item stands in the bar, unless it collapses", () => {
  const shown = (showAsAction) => convert("android.widget.ActionMenuView", {}, { children: [item({ title: "Search", showAsAction, actionLayout: text("Find") })] }).content[0].tag;
  assert.equal(shown("always"), "TextView");
  assert.equal(shown("always|collapseActionView"), "MenuItem.action");
});

test("the icon of the start window is larger without a plate of another color", () => {
  const size = (args) => convert("android.window.SplashScreenView", { windowSplashScreenAnimatedIcon: "i", ...args }).content[0].style;
  assert.equal(size({}).width, 192);
  assert.equal(size({ windowSplashScreenBackground: "#112233", windowSplashScreenIconBackgroundColor: "#112233" }).width, 192);
  assert.equal(size({ windowSplashScreenIconBackgroundColor: "#FFFFFF" }).width, 160);
});

test("the title of an action in the bar of Material is in capitals without letter spacing", () => {
  for (const name of ["android-material", "android-material2"]) {
    const { controls } = JSON.parse(readFileSync(new URL(`../../rules/controls/${name}.v1.json`, import.meta.url), "utf8"));
    const { textTransform, letterSpacing } = controls["toolbar-button"].root.parts.find((part) => part.name === "label").style;
    assert.deepEqual([name, textTransform, letterSpacing], [name, "uppercase", 0]);
  }
});

test("a layout hands the insets of a toolbar and the ground of a search field to the control", async () => {
  const { androidLayout } = await import("./android.mjs");
  const view = (written) => androidLayout("bar.xml", `<${written} xmlns:android="http://schemas.android.com/apk/res/android"/>`, { direction: "ltr" })[0];
  const bar = view('Toolbar android:title="Page" android:contentInsetStart="40dp"');
  assert.deepEqual(bar.control.numbers, { "inset-start": 40 });
  assert.equal(bar.parts, undefined);
  const { control } = view('SearchView android:queryHint="Find" android:queryBackground="#ff0000"');
  assert.deepEqual(control.parts.map(({ part, style }) => [part, style[0].value.value]), [["surface", "#ff0000ff"]]);
});
