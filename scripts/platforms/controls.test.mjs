import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";
import { platforms as content } from "../../adapters/native-map/content.mts";
import { bindingFor, controlTree, readControl } from "../../adapters/native-map/controls.mjs";
import { androidLayout } from "./android.mjs";
import { convertElement } from "./convert.mjs";
import { controlOf, lookTables } from "./look-tables.mjs";
import { table as adwaitaTable } from "./adwaita-look.mjs";
import { table as androidTable } from "./android-look.mjs";
import { DESIGN as MATERIAL } from "./android-material-look.mjs";
import { DESIGN as OLDER_MATERIAL } from "./android-material2-look.mjs";
import { buildLook } from "./android-material-look/table.mjs";
import { table as gtkTable } from "./gtk-look.mjs";
import { table as composeTable } from "./compose-look.mjs";
import { rewrite as cupertinoLook } from "./cupertino-look.mjs";
import { measuredFiles as uikitFiles, table as uikitTable } from "./uikit-look.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const schema = read("schemas/source-model.v1.schema.json");
const bindings = read("rules/controls/bindings.v1.json");
const looks = lookTables();
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const isNode = ajv.getSchema(schema.$id + "#/$defs/node");
const location = { file: "A.kt", line: 1, column: 1, start: 0, end: 20 };
const compose = (type, args = {}, more = {}) => ({ platform: "compose", type, arguments: args, location, ...more });
const tree = (root) => {
  const node = controlTree(root, convertElement);
  assert.ok(isNode(node), ajv.errorsText(isNode.errors));
  return node;
};

test("a widget with its arguments becomes a control", () => {
  assert.deepEqual(tree(compose("Switch", { checked: true, enabled: false })), {
    kind: "element",
    id: "root",
    tag: "Switch",
    location,
    control: { kind: "switch", look: "compose", state: ["disabled", "checked"] },
  });
});

test("the label and icon of a widget go to their slots, its content does not", () => {
  const node = tree(
    compose("NavigationBarItem", { selected: true, label: "Home", icon: { type: "Icon" } }, { children: ["More"] }),
  );
  assert.deepEqual(node.control, {
    kind: "tab-bar-item",
    look: "compose",
    state: ["selected"],
    slots: { icon: ["root.0"], label: ["root.1"] },
  });
  assert.deepEqual(node.children.map(({ id, kind }) => [id, kind]), [
    ["root.0", "element"],
    ["root.1", "text"],
    ["root.2", "text"],
  ]);
  assert.equal(node.children[0].control.kind, "icon");
});

test("one class can be several controls", () => {
  const kind = (platform, type, args) => readControl({ platform, type, arguments: args }).control;
  // SwiftUI: "A progress view can show both determinate and indeterminate progress."
  assert.equal(kind("ios", "ProgressView", {}).kind, "progress-ring");
  assert.deepEqual(kind("ios", "ProgressView", { value: 3, total: 5 }), {
    kind: "progress-bar",
    look: "uikit",
    numbers: { maximum: 5, value: 3 },
  });
  // GTK: a check button in a group is a radio button.
  assert.equal(kind("gtk", "GtkCheckButton", { active: true }).kind, "checkbox");
  assert.equal(kind("gtk", "GtkCheckButton", { group: "other" }).kind, "radio-button");
  assert.equal(kind("ios", "Picker", { pickerStyle: "wheel" }).kind, "picker-wheel");
});

test("the compose look is what its generator writes from the Compose host's measurements", () => {
  const generated = composeTable(read("rules/controls/measured/compose.v1.json"), read("rules/controls/material3.v1.json"));
  assert.deepEqual(read("rules/controls/compose.v1.json"), generated);
  // Compose 1.13 draws an outlined button in outlineVariant and onSurfaceVariant
  // (ButtonDefaults.outlinedButtonBorder and outlinedButtonColors in the measured file).
  const outlined = generated.controls.button.root.when.find((rule) => rule.if.join() === "variant:outlined,!disabled");
  assert.deepEqual(outlined.style, { background: "#00000000", color: "$onSurfaceVariant", borderColor: "$outlineVariant" });
  // The slider pads to the 48 dp minimum interactive size the host measured.
  assert.equal(generated.controls.slider.root.style.minInteractiveSize, 48);
});

test("the uikit look is what its generator writes from the UIKit host's measurements", () => {
  const generated = uikitTable(uikitFiles());
  assert.deepEqual(read("rules/controls/uikit.v1.json"), generated);
  // The host reads the edge of dark glass as #373737 on a side, over #1a1a1a. At eight pixels per
  // point AppKit's glass, with the same fill and edge, is #464646 where it faces the light.
  assert.equal(generated.colors.glassLight.dark, "#464646");
  const inactive = generated.controls.button.root.when.filter((rule) => rule.if.join() === "variant:glass,inactive");
  assert.equal(inactive.at(-1).style.surfaceLighting, "none");
});

test("the adwaita look is what its generator writes from the GTK host's measurements", () => {
  const known = read("rules/controls/adwaita.v1.json");
  const generated = adwaitaTable(read("rules/controls/measured/gtk.v1.json"), known);
  assert.deepEqual(known, generated);
  assert.deepEqual([generated.colors.view.light, generated.colors.view.dark], ["#ffffff", "#1d1d20"]);
  const { width, height } = generated.controls.switch.root.style;
  assert.deepEqual([width, height], [46, 26]);
});

test("a look value that the GTK pictures do not show is refused", () => {
  const measured = structuredClone(read("rules/controls/measured/gtk.v1.json"));
  measured.cases["switch-checked"].scenes.dark.measured.track = "#112233";
  assert.throws(() => adwaitaTable(measured, read("rules/controls/adwaita.v1.json")), /switch-checked shows #112233 at track in dark/);
});

test("the android-views look is what its generator writes from the framework's own views", () => {
  const known = read("rules/controls/android-views.v1.json");
  const measured = read("rules/controls/measured/android.v1.json");
  assert.deepEqual(androidTable(measured, known), known);
  // Every kind of view the host drew has an entry read from it.
  for (const kind of new Set(Object.values(measured.cases).map((one) => one.kind)))
    if (!["clock", "keyboard", "navigation-bar", "zoom-controls"].includes(kind)) assert.equal(known.controls[kind].source, "measured", kind);
});

test("the looks of Material Components are what their generator writes from the library's own views", () => {
  const drawnAlike = { "android-material": ["card", "divider", "menu"], "android-material2": [] };
  for (const design of [MATERIAL, OLDER_MATERIAL]) {
    const known = read(`rules/controls/${design.look}.v1.json`);
    const measured = read(`rules/controls/measured/${design.look}.v1.json`);
    assert.deepEqual(buildLook(design, measured), known);
    assert.equal(known.extends, "material3");
    // A kind without an entry is one that `material3` draws alike.
    const kinds = new Set(Object.values(measured.cases).map((one) => one.kind));
    assert.deepEqual([...kinds].filter((kind) => !known.controls[kind]).sort(), drawnAlike[design.look]);
  }
  const changed = structuredClone(read("rules/controls/measured/android-material.v1.json"));
  changed.cases.button.parts.labels[0].font.size = 15;
  assert.throws(() => buildLook(MATERIAL, changed), /labelLarge is 15sp in button/);
  const older = structuredClone(read("rules/controls/measured/android-material2.v1.json"));
  older.cases["button-hovered"].scenes.dark.measured.fill = "#112233";
  assert.throws(() => buildLook(OLDER_MATERIAL, older), /button-hovered shows #112233 at fill in dark/);
});

test("a color that Android's picture does not show stops the generator of the android-views look", () => {
  const measured = structuredClone(read("rules/controls/measured/android.v1.json"));
  measured.cases["rating-bar"].scenes.dark.measured.full = "#112233";
  assert.throws(() => androidTable(measured, read("rules/controls/android-views.v1.json")), /rating-bar shows #112233 at full in dark/);
});

test("the gtk look is what its generator writes from the pictures of GTK's own theme", () => {
  const measured = read("rules/controls/measured/gtk-default.v1.json");
  const generated = gtkTable(measured);
  assert.deepEqual(read("rules/controls/gtk.v1.json"), generated);
  // Its colors are opaque and its boxes have an edge, unlike those of libadwaita.
  assert.equal(generated.extends, undefined);
  assert.deepEqual([generated.colors.view.light, generated.colors.view.dark], ["#ffffff", "#2d2d2d"]);
  assert.equal(generated.controls.button.root.style.border, 1);
  const changed = structuredClone(measured);
  changed.cases["button-hovered"].scenes.dark.measured.column.edge[0] = "#112233";
  assert.throws(() => gtkTable(changed), /button-hovered shows #112233 at column.edge.0 in dark/);
});

test("macOS controls take the look that the AppKit host measured", () => {
  const read = (type, args) => readControl({ platform: "macos", type, arguments: args }).control;
  // `NSButton(checkboxWithTitle:target:action:)` makes a checkbox.
  assert.deepEqual(read("AppKit.NSButton", { checkboxWithTitle: "Wrap", state: "on" }), {
    kind: "checkbox",
    look: "appkit",
    state: ["checked"],
  });
  // A key equivalent of Return makes the default button.
  assert.equal(read("NSButton", { keyEquivalent: "\r" }).variant, "default");
  assert.equal(read("NSButton", { bezelStyle: "rounded" }).variant, "push");
  assert.deepEqual(read("NSProgressIndicator", { style: "spinning", isIndeterminate: true }), {
    kind: "progress-ring",
    look: "appkit",
    state: ["indeterminate"],
  });
  assert.equal(read("NSSwitch", { controlSize: "extraLarge" }).size, "extra-large");
  // A SwiftUI toggle draws as a checkbox on macOS, unless its style says otherwise.
  assert.equal(read("SwiftUI.Toggle", { isOn: true }).kind, "checkbox");
  assert.equal(read("Toggle", { toggleStyle: "switch" }).kind, "switch");
  assert.equal(read("NSBox", { boxType: "separator" }).kind, "divider");
});

test("Flutter widgets take the look of their library", () => {
  const read = (type, args) => readControl({ platform: "flutter", type, arguments: args }).control;
  assert.deepEqual(read("material.Switch", { value: true, onChanged: null }), {
    kind: "switch",
    look: "flutter",
    state: ["disabled", "checked"],
  });
  assert.equal(read("cupertino.CupertinoSwitch", { value: false }).look, "cupertino");
  assert.deepEqual(read("material.Checkbox", { value: null }).state, ["mixed"]);
  assert.deepEqual(read("material.CircularProgressIndicator", {}).state, ["indeterminate"]);
});

test("the cupertino look holds the colors and inks the Flutter host measured", () => {
  const text = readFileSync(new URL("../../rules/controls/cupertino.v1.json", import.meta.url), "utf8");
  const measured = read("rules/controls/measured/flutter.v1.json");
  assert.equal(cupertinoLook(text, measured), text);
  const colors = JSON.parse(text).colors;
  assert.deepEqual([colors.systemBlue.light, colors.systemBlue.dark], ["#007aff", "#0a84ff"]);
  assert.deepEqual([colors.checkFill.dark, colors.checkMark.dark], ["#3264d7", "#dee8f8"]);
});

test("an argument that is not understood is reported, not dropped", () => {
  const node = tree(compose("Switch", { checked: "isOn", sparkle: 3 }));
  assert.equal(node.control.state, undefined);
  assert.deepEqual(
    node.unresolvedStyle.map(({ reason }) => reason),
    [
      "The argument checked of Switch is not a known part of the control",
      "The argument sparkle of Switch is not a known part of the control",
    ],
  );
});

test("the style facts of a widget stay its own declarations", () => {
  const path = "androidx.compose.ui.draw.AlphaKt.alpha";
  const node = tree(compose("Switch", {}, { facts: [{ platform: "Compose", path, value: 0.5, from: { syntax: "modifier", text: "alpha(0.5f)", location } }] }));
  assert.equal(node.control.kind, "switch");
  assert.deepEqual(node.style.map(({ property }) => property), ["opacity", "clipShape"]);
});

test("the button texts of a WinUI dialog become buttons", () => {
  const node = tree({
    platform: "winui",
    type: "ContentDialog",
    location,
    arguments: { Title: "Delete?", PrimaryButtonText: "Delete", CloseButtonText: "Cancel" },
  });
  assert.deepEqual(node.control.slots, { actions: ["root.0", "root.1"], title: ["root.2"] });
  assert.deepEqual(node.children[0].control, { kind: "button", look: "winui", variant: "accent" });
});

test("an Android layout holds controls", () => {
  const xml = `<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android">
    <Switch android:checked="true" android:text="Wi-Fi"/>
    <ProgressBar style="?android:attr/progressBarStyleHorizontal" android:progress="40"/>
    <CheckBox android:text="@string/remember"/></LinearLayout>`;
  const elements = androidLayout("a.xml", xml);
  assert.deepEqual(elements.map(({ control }) => control), [
    undefined,
    { kind: "switch", look: "android-views", state: ["checked"] },
    { kind: "progress-bar", look: "android-views", numbers: { value: 40 } },
    { kind: "checkbox", look: "android-views" },
  ]);
  assert.deepEqual(elements[1].controlTexts, { content: "Wi-Fi" });
});

test("the style of an Android view says how the control looks", () => {
  const styled = (tag, style) => androidLayout("a.xml", `<${tag} style="${style}"/>`)[0].control;
  const cases = [
    ["Button", "?android:attr/borderlessButtonStyle", { variant: "borderless" }],
    ["Button", "@android:style/Widget.Material.Light.Button.Borderless.Colored", { variant: "borderless-colored" }],
    ["Button", "@android:style/Widget.DeviceDefault.Button.Colored", { variant: "colored" }],
    ["Button", "?attr/buttonBarPositiveButtonStyle", { variant: "button-bar" }],
    ["Button", "?android:attr/buttonStyleSmall", { size: "small" }],
    ["Button", "@style/Fancy.Button.Colored", {}],
    ["ProgressBar", "?android:attr/progressBarStyleLarge", { size: "large" }],
    ["ProgressBar", "@style/Widget.AppCompat.ProgressBar.Horizontal", { kind: "progress-bar" }],
    ["RatingBar", "?android:attr/ratingBarStyleIndicator", { size: "indicator" }],
  ];
  for (const [tag, style, expected] of cases) {
    const { look, kind, ...rest } = styled(tag, style);
    assert.equal(look, "android-views");
    assert.deepEqual(rest, Object.fromEntries(Object.entries(expected).filter(([name]) => name !== "kind")), style);
    if (expected.kind) assert.equal(kind, expected.kind);
  }
});

test("the views of Material Components take the look of the library", () => {
  const material = "com.google.android.material.";
  const layout = (xml, options) => androidLayout("a.xml", `<LinearLayout xmlns:android="a" xmlns:app="b">${xml}</LinearLayout>`.replace('"a"', '"http://schemas.android.com/apk/res/android"').replace('"b"', '"http://schemas.android.com/apk/res-auto"'), options).slice(1);
  const look = "android-material";
  const [button] = layout(`<${material}button.MaterialButton style="?attr/materialButtonTonalStyle" android:text="Save"/>`);
  assert.deepEqual([button.control, button.controlTexts], [{ kind: "button", look, variant: "tonal" }, { content: "Save" }]);
  // A style of the library or a theme of it makes a plain tag a view of the library.
  assert.deepEqual(layout(`<Button style="@style/Widget.Material3.Button.IconButton.Filled"/>`)[0].control, { kind: "icon-button", look, variant: "filled" });
  assert.deepEqual(layout(`<CheckBox android:checked="true"/>`, { theme: "Theme.Material3.DayNight" })[0].control, { kind: "checkbox", look, state: ["checked"] });
  assert.equal(layout(`<CheckBox/>`)[0].control.look, "android-views");
  // The text of a field is typed into a view inside it.
  const [field, text] = layout(`<${material}textfield.TextInputLayout android:hint="Name"><${material}textfield.TextInputEditText android:text="Ada" android:enabled="false"/></${material}textfield.TextInputLayout>`);
  assert.deepEqual([field.control, field.controlTexts], [{ kind: "text-field", look, variant: "outlined", state: ["disabled"] }, { label: "Name", text: "Ada" }]);
  assert.equal(text.control, undefined);
  const [group, segment] = layout(`<${material}button.MaterialButtonToggleGroup><${material}button.MaterialButton android:text="Day"/></${material}button.MaterialButtonToggleGroup>`);
  assert.deepEqual([group.control.kind, segment.control.kind], ["segmented-control", "segment"]);
  assert.deepEqual(layout(`<${material}slider.Slider android:value="40" android:valueFrom="0" android:valueTo="100"/>`)[0].control.numbers, { maximum: 100, minimum: 0, value: 40 });
});

test("a theme or a style of the design before Material 3 gives the look of that design", () => {
  const material = "com.google.android.material.";
  const names = 'xmlns:android="http://schemas.android.com/apk/res/android"';
  const layout = (xml, theme) => androidLayout("a.xml", `<FrameLayout ${names}>${xml}</FrameLayout>`, { theme }).slice(1).map(({ control }) => control);
  const [look, newer, theme] = ["android-material2", "android-material", "Theme.MaterialComponents.DayNight.DarkActionBar"];
  assert.deepEqual(layout(`<Button/><CheckBox/><Switch/>`, theme).map((one) => one.look), [look, look, "android-views"]);
  assert.deepEqual(layout(`<Button style="@style/Widget.MaterialComponents.Button.UnelevatedButton"/>`), [{ kind: "button", look, variant: "unelevated" }]);
  // The style of a view comes before the theme.
  const button = `<${material}button.MaterialButton style="@style/Widget.Material3.Button.OutlinedButton"/>`;
  assert.deepEqual(layout(button, theme), [{ kind: "button", look: newer, variant: "outlined" }]);
  const field = (style) => `<${material}textfield.TextInputLayout style="${style}"/>`;
  assert.deepEqual(layout(field("@style/Widget.MaterialComponents.TextInputLayout.OutlinedBox.Dense")), [{ kind: "text-field", look, variant: "outlined", size: "dense" }]);
  assert.deepEqual(layout(field(""), theme), [{ kind: "text-field", look, variant: "filled" }]);
  assert.deepEqual(layout(`<${material}chip.Chip style="@style/Widget.MaterialComponents.Chip.Choice" android:checked="true"/>`), [{ kind: "chip", look, variant: "choice", state: ["selected"] }]);
  const bar = (type, style) => layout(`<${material}${type} style="@style/Widget.MaterialComponents.${style}"/>`)[0];
  assert.deepEqual(bar("appbar.MaterialToolbar", "Toolbar.Primary"), { kind: "navigation-bar", look, variant: "primary" });
  assert.deepEqual(bar("bottomnavigation.BottomNavigationView", "BottomNavigationView.Colored"), { kind: "tab-bar", look, variant: "primary" });
  // Only one of the designs has these views.
  assert.deepEqual(layout(`<${material}switchmaterial.SwitchMaterial/>`), [{ kind: "switch", look }]);
  assert.deepEqual(layout(`<${material}switchmaterial.SwitchMaterial/>`, "Theme.Material3.Light"), [undefined]);
  assert.deepEqual(layout(`<${material}materialswitch.MaterialSwitch/>`, theme), [{ kind: "switch", look: newer }]);
});

test("a view of Material Components is read with the place it stands in", () => {
  const material = "com.google.android.material.";
  const names = 'xmlns:android="http://schemas.android.com/apk/res/android"';
  const layout = (xml) => androidLayout("a.xml", `<FrameLayout ${names}>${xml}</FrameLayout>`).slice(1).map(({ control }) => control);
  const look = "android-material";
  const icon = `<${material}button.MaterialButton style="?attr/materialIconButtonStyle"/>`;
  const bar = (type, inside, style = "") => layout(`<${material}${type} ${style}>${inside}</${material}${type}>`);
  const button = { kind: "icon-button", look, variant: "toolbar" };
  assert.deepEqual(bar("dockedtoolbar.DockedToolbarLayout", icon, 'style="?attr/dockedToolbarVibrantStyle"'), [{ kind: "toolbar", look, variant: "docked-vibrant" }, button]);
  const upright = `<LinearLayout android:orientation="vertical">${icon}</LinearLayout>`;
  assert.deepEqual(bar("floatingtoolbar.FloatingToolbarLayout", upright), [{ kind: "toolbar", look, variant: "floating-vertical" }, undefined, button]);
  assert.deepEqual(layout(icon), [{ kind: "icon-button", look }]);
  const drawer = `<${material}navigation.NavigationView/>`;
  assert.deepEqual(layout(drawer), [{ kind: "navigation-drawer", look, variant: "permanent" }]);
  const over = "androidx.drawerlayout.widget.DrawerLayout";
  assert.deepEqual(layout(`<${over}>${drawer}</${over}>`)[1], { kind: "navigation-drawer", look });
  const split = (style, checked) => `<${material}button.MaterialButton style="@style/Widget.Material3.SplitButton.${style}" android:checked="${checked}"/>`;
  assert.deepEqual(bar("button.MaterialSplitButton", split("LeadingButton.Filled", false) + split("IconButton.Filled", true)), [
    { kind: "split-button", look },
    { kind: "split-button-leading", look, variant: "filled" },
    { kind: "split-button-trailing", look, variant: "filled", state: ["selected"] },
  ]);
  assert.deepEqual(layout(`<${material}loadingindicator.LoadingIndicator/>`), [{ kind: "progress-ring", look, variant: "morphing", state: ["indeterminate"] }]);
  assert.deepEqual(layout(`<${material}listitem.ListItemCardView style="?attr/listItemCardViewSegmentedStyle" android:checked="true"/>`), [{ kind: "list-row", look, variant: "segmented", state: ["selected"] }]);
  const list = (manager) => `<androidx.recyclerview.widget.RecyclerView xmlns:app="http://schemas.android.com/apk/res-auto" app:layoutManager="${manager}"/>`;
  assert.deepEqual(layout(list(`${material}carousel.CarouselLayoutManager`)), [{ kind: "carousel", look }]);
  assert.deepEqual(layout(list("LinearLayoutManager")), [undefined]);
  assert.deepEqual(layout(`<${material}search.SearchView android:hint="Search"/>`), [{ kind: "search-view", look, variant: "full-screen" }]);
  assert.deepEqual(layout(`<${material}floatingactionbutton.FloatingActionButton style="@style/Widget.Material3.FloatingActionButton.Small.Tertiary"/>`), [{ kind: "floating-action-button", look, variant: "tertiary", size: "small" }]);
});

test("a GridView is a grid of equal columns without a control of its own", () => {
  const [grid] = androidLayout("a.xml", `<GridView xmlns:android="http://schemas.android.com/apk/res/android" android:numColumns="3"/>`);
  assert.equal(grid.control, undefined);
  const value = (name) => grid.style.find(({ property }) => property === name).value;
  assert.equal(value("display").value, "grid");
  assert.deepEqual(value("gridTemplateColumns").tracks.map(({ max }) => max), [{ fr: 1 }, { fr: 1 }, { fr: 1 }]);
});

test("a class that is no platform control stays without one", () => {
  assert.equal(bindingFor("compose", "Column"), undefined);
  assert.equal(readControl({ platform: "compose", type: "toString" }), undefined);
  assert.equal(tree({ platform: "compose", type: "Column", location, children: ["a"] }).control, undefined);
});

/** Every kind of control that a rule names, by itself or for a value of an argument, with the
 * look that draws it. */
function* kindsIn(rule, look) {
  if (!rule || typeof rule !== "object") return;
  // The value of a style says what it is as well: `{"kind": "color", "value": …}`.
  if (Object.hasOwn(rule, "kind") && Object.hasOwn(rule, "value")) return;
  const inside = rule.look ?? look;
  for (const [key, value] of Object.entries(rule)) {
    const names = key === "kindWhen" && typeof value !== "string" ? Object.values(value) : [value];
    const isKind = ["kind", "kindWhen", "draws", "shows", "item"].includes(key) && names.every((name) => typeof name === "string");
    if (isKind) yield* names.map((name) => [inside, name]);
    // The styles of the box around a window are values, and a call gives arguments, not kinds.
    else if (key !== "box" && key !== "gives") yield* kindsIn(value, inside);
  }
}

test("every binding names a kind that its look draws, or one that is documented as open", () => {
  const undrawn = new Set();
  for (const [platform, table] of Object.entries(bindings.platforms)) {
    const look = looks[table.look];
    assert.ok(look, `${platform} has a look`);
    // Classes name a kind, and so do some of their arguments and the entries of a control.
    for (const [name, kind] of kindsIn([table.classes, content[platform]], table.look))
      if (!controlOf(looks, name, kind)) undrawn.add(`${name}/${kind}`);
  }
  // The kinds without a published description are listed in the document, one row per look.
  const document = readFileSync(new URL("../../docs/en/platform-inventory.md", import.meta.url), "utf8");
  const isListed = (name) => {
    const [look, kind] = name.split("/");
    const row = document.split("\n").find((line) => line.startsWith(`| \`${look}\` |`)) ?? "";
    return row.includes("`" + kind + "`");
  };
  assert.deepEqual([...undrawn].filter((name) => !isListed(name)).sort(), [], "kinds that are not documented as open");
});

test("a word means something else beside another argument, and one that decides wins wherever it stands", () => {
  const read = (type, args) => readControl({ platform: "macos", type, arguments: args }).control;
  // Only a glass button has a prominent glass.
  assert.equal(read("AppKit.NSButton", { tintProminence: "primary" }).variant, "default");
  assert.equal(read("AppKit.NSButton", { tintProminence: "primary", bezelStyle: "glass" }).variant, "prominent-glass");
  assert.equal(read("AppKit.NSButton", { isBordered: false, bezelStyle: "toolbar" }).variant, "borderless");
  // The border of a page shows only without tabs.
  assert.equal(read("AppKit.NSTabView", { tabPosition: "none", tabViewBorderType: "line" }).variant, "line");
  assert.equal(read("AppKit.NSTabView", { tabPosition: "left" }).variant, "left");
  // The corner of a button belongs to its size.
  const corner = (more) => readControl({ platform: "ios", type: "UIKit.UIButton", arguments: { cornerStyle: "large", ...more } }).control.numbers;
  assert.deepEqual(corner({}), { radius: 8.625, rectangle: 1 });
  assert.deepEqual(corner({ buttonSize: "large" }), { radius: 12.625, rectangle: 1 });
});

test("a constant can hide several parts of a control, and place others", () => {
  const read = (type, args) => readControl({ platform: "macos", type, arguments: args });
  assert.deepEqual(read("AppKit.NSWindow", { titleVisibility: "hidden" }).hidden, ["title", "subtitle"]);
  assert.deepEqual(read("AppKit.NSBox", { titlePosition: "noTitle" }).hidden, ["title"]);
  const below = read("AppKit.NSBox", { titlePosition: "belowTop" });
  assert.deepEqual([below.hidden, below.control.numbers], [[], { "title-inside": 1 }]);
  assert.deepEqual(read("AppKit.NSBox", { titlePosition: "middle" }).unresolved, ["titlePosition"]);
});

test("a style that the application makes replaces the control with its body", () => {
  const styled = (style) =>
    tree({ platform: "macos", type: "SwiftUI.GroupBox", arguments: { _: "Box" }, modifiers: [{ name: "groupBoxStyle", arguments: { _: style } }], location });
  const node = styled({ type: "App.Card", arguments: { makeBody: { type: "SwiftUICore.Text", arguments: { _: "Card" } } } });
  assert.match(JSON.stringify(node), /Card/);
  assert.doesNotMatch(JSON.stringify(node), /group-box/);
});

test("the Flutter logo shows the picture that the caller passes", () => {
  const picture = { type: "widgets.Image", arguments: { image: "assets/mark.png", width: 166, height: 202 } };
  const logo = (args) => tree({ platform: "flutter", type: "widgets.FlutterLogo", arguments: args, location });
  const node = logo({ size: 48, style: "stacked", picture });
  assert.deepEqual(node.control, {
    kind: "brand-logo",
    look: "flutter",
    variant: "stacked",
    numbers: { size: 48 },
    slots: { mark: ["root.0"] },
  });
  assert.equal(node.unresolvedStyle, undefined);
  assert.deepEqual(logo({}).control, { kind: "brand-logo", look: "flutter" });
});

test("a word that the table of a control does not list is reported", () => {
  const banner = (location) => readControl({ platform: "flutter", type: "widgets.Banner", arguments: { message: "A", location } });
  assert.equal(banner("topEnd").control.variant, "top-end");
  // The same constant under its full name.
  assert.equal(banner("BannerLocation.topEnd").control.variant, "top-end");
  assert.deepEqual(banner("BannerLocation.middle").unresolved, ["location"]);
  assert.deepEqual(banner("topEnd").unresolved, []);
});

// The core refuses a style with a color word such as `transparent`, and the control stays undrawn.
test("a color in the style of a look is a name of the look, a hex value or inherited", () => {
  const strange = (node, isStyle) =>
    Object.entries(node ?? {}).flatMap(([name, value]) =>
      typeof value === "string" ? (isStyle && /^(background|color|.*Color)$/.test(name) && !/^([$#]|inherit$)/.test(value) ? [`${name}: ${value}`] : []) : typeof value === "object" ? strange(value, name === "style" || name === "selection") : [],
    );
  assert.deepEqual(strange({ style: { background: "transparent", width: "auto" } }), ["background: transparent"]);
  for (const [name, { controls }] of Object.entries(looks)) assert.deepEqual([name, strange(controls)], [name, []]);
});

test("a look names only colors and pictures that it or the look it extends has", () => {
  const chain = (name) => (name ? [looks[name], ...chain(looks[name].extends)] : []);
  const known = (name, field) => new Set(chain(name).flatMap((look) => Object.keys(look[field] ?? {})));
  for (const [name, { controls, glyphs }] of Object.entries(looks)) {
    const text = JSON.stringify(controls);
    const [colors, drawings] = [known(name, "colors"), known(name, "glyphs")];
    const lacking = [...text.matchAll(/\$([A-Za-z]\w*)/g)].filter(([, color]) => !colors.has(color)).map(([, color]) => color);
    assert.deepEqual([...new Set(lacking)], [], `${name}: colors`);
    const undrawn = [...text.matchAll(/"glyph":"([^"{]+)"/g)].filter(([, glyph]) => !drawings.has(glyph)).map(([, glyph]) => glyph);
    assert.deepEqual([...new Set(undrawn)], [], `${name}: pictures`);
    for (const [glyph, { viewBox }] of Object.entries(glyphs ?? {})) assert.equal(typeof viewBox, "string", `${name}: ${glyph}`);
  }
});

test("a named constructor makes the control of its class", () => {
  const shown = (type, given) => controlTree({ platform: "flutter", type, arguments: given, location }, () => ({})).control;
  assert.deepEqual(shown("material.FilledButton.tonal", { child: "Go" }), { ...shown("material.FilledButton", { child: "Go" }), variant: "tonal" });
  assert.deepEqual(shown("material.ElevatedButton.icon", { label: "Go" }).variant, "elevated");
  assert.equal(shown("material.FloatingActionButton.large", { child: "+" }).size, "large");
  assert.equal(shown("cupertino.CupertinoButton.filled", { child: "Go", sizeStyle: "CupertinoButtonSize.small" }).size, "small");
  // A constructor that no rule knows stays open.
  assert.equal(bindingFor("flutter", "material.TabBar.secondary"), undefined);
});
