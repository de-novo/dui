import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";
import { ACTIONS } from "../../adapters/native-map/content-actions.mts";
import { readContent } from "../../adapters/native-map/content-host.mts";
import { conceptTables, contentRule, platforms } from "../../adapters/native-map/content.mts";
import { controlTree } from "../../adapters/native-map/controls.mts";
import { atPlace, isNaming, prepare } from "../../adapters/native-map/widgets.mts";
import { iconSymbol } from "../../adapters/native-map/icon-host.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const schema = read("schemas/source-model.v1.schema.json");
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const isNode = ajv.getSchema(schema.$id + "#/$defs/node");
const location = { file: "a", line: 1, column: 1, start: 0, end: 20 };
const tree = (platform, type, args, more = {}) => {
  const node = controlTree({ platform, type, arguments: args, location, ...more }, convertElement);
  assert.ok(isNode(node), ajv.errorsText(isNode.errors));
  return node;
};
const styles = (node) => Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, value.value]));
const texts = (node) => (node.kind === "text" ? [node.parts[0].value] : (node.children ?? []).flatMap(texts));

test("a class that says an argument changes nothing keeps it from the rule of every class", () => {
  const given = (type) => prepare({ platform: "gtk", type, arguments: { "icon-name": "go-home" } }).arguments["icon-name"];
  assert.deepEqual(given("GtkButton"), { type: "GtkImage", arguments: { "icon-name": "go-home" } });
  assert.equal(given("GtkStackPage"), "go-home");
});

test("a callback without a result keeps its argument name through the tool boundary", () => {
  const widget = { platform: "ios", type: "UIKit.UIAlertAction", arguments: { title: undefined } };
  const prepared = prepare(widget);
  const content = readContent({ ...widget, arguments: prepared.arguments }, "class", prepared.class);
  assert.deepEqual(content.uncalled, ["title"]);
  assert.deepEqual(content.unresolved, ["title"]);
});

test("missing Flutter results neither mask a tab index nor pass a new value to descendants", () => {
  const outer = { initialIndex: 2 };
  const tabs = { type: "material.TabBarView", arguments: { controller: undefined } };
  assert.deepEqual(atPlace(tabs, outer, "flutter"), {
    ...tabs, environment: outer, arguments: { initialIndex: 2, controller: undefined },
  });
  const controller = { type: "material.DefaultTabController", arguments: { initialIndex: undefined } };
  assert.deepEqual(atPlace(controller, outer, "flutter"), { ...controller, environment: outer });
  const data = { type: "widgets.MediaQueryData", arguments: { alwaysUse24HourFormat: undefined } };
  const query = { type: "widgets.MediaQuery", arguments: { data } };
  assert.deepEqual(atPlace(query, {}, "flutter"), query);
});

// Compare complete models with the pre-migration reader. The short proof form omits
// source locations and unresolved declarations.
test("the inherited appearance reaches a button through its named and positional labels", () => {
  const modifiers = [{ name: "environment", arguments: { _: "\\.appearsActive", value: false } }];
  const expected = {
    kind: "element", id: "root", tag: "SwiftUI.Button", location,
    control: { kind: "button", look: "appkit", variant: "bordered-prominent", state: ["inactive"], slots: { label: ["root.0"] } },
    children: [{ kind: "text", id: "root.0", parts: [{ kind: "literal", value: "Go" }], location }],
  };
  for (const label of [{ _: "Go" }, { label: "Go" }]) {
    assert.deepEqual(tree("macos", "SwiftUI.Button", { ...label, buttonStyle: "borderedProminent" }, { modifiers }), expected);
  }
});

test("a missing carousel callback retains its diagnostic and source", () => {
  const tag = "HorizontalCenteredHeroCarousel";
  assert.deepEqual(tree("compose", tag, {}), {
    kind: "element", id: "root", tag, location,
    control: { kind: "carousel", look: "compose", variant: "centered-hero" },
    unresolvedStyle: [{
      syntax: "inline", text: tag, location,
      reason: "What the code in content of HorizontalCenteredHeroCarousel returns for its items is not known",
    }],
  });
});

test("an icon name becomes a glyph of the font that has it", () => {
  // Flutter: `static const IconData home = IconData(0xe318, fontFamily: 'MaterialIcons');`
  const home = tree("flutter", "widgets.Icon", { icon: "Icons.home" });
  assert.deepEqual(home.symbol, {
    set: "material-icons",
    name: "home",
    glyph: { character: "\ue318", families: ["MaterialIcons"] },
  });
  assert.equal(styles(home).fontSize, 24);
  assert.equal(home.unresolvedStyle, undefined);
  // `matchTextDirection: true` on the constant.
  assert.equal(styles(tree("flutter", "widgets.Icon", { icon: "Icons.arrow_back" })).contentMirroring, "rtl");
  assert.equal(
    styles(tree("compose", "Icon", { imageVector: "Icons.AutoMirrored.Filled.ArrowBack" })).contentMirroring,
    "rtl",
  );
  // WinUI `Symbol.Home` is 57615.
  assert.equal(tree("winui", "SymbolIcon", { Symbol: "Home" }).symbol.glyph.character.codePointAt(0), 57615);
  assert.deepEqual(tree("gtk", "GtkImage", { "icon-name": "go-home-symbolic" }).symbol, {
    set: "freedesktop",
    name: "go-home-symbolic",
  });
});

test("an adaptive icon follows the target platform", () => {
  // `Icons.adaptive.share`: `_isCupertino() ? Icons.ios_share : Icons.share`.
  const share = (more) => tree("flutter", "widgets.Icon", { icon: "Icons.adaptive.share" }, more);
  assert.equal(share({ apple: true }).symbol.name, "ios_share");
  assert.equal(share({ apple: false }).symbol.name, "share");
  assert.equal(share({}).unresolvedStyle.length, 1);
});

test("an icon of the application's own font keeps its code point", () => {
  const icon = { type: "widgets.IconData", arguments: { codePoint: 0xe900, fontFamily: "Brand", fontPackage: "brand_icons" } };
  assert.deepEqual(tree("flutter", "widgets.Icon", { icon }).symbol, {
    set: "custom",
    name: "U+E900",
    glyph: { character: "\ue900", families: ["packages/brand_icons/Brand"] },
  });
  // The default font of a WinUI FontIcon is SymbolThemeFontFamily.
  assert.deepEqual(tree("winui", "FontIcon", { Glyph: "\ue80f" }).symbol.glyph.families, [
    "Segoe Fluent Icons",
    "Segoe MDL2 Assets",
  ]);
  assert.deepEqual(tree("winui", "FontIcon", { Glyph: "A", FontFamily: "/Assets/a.ttf#Brand" }).symbol.glyph.families, ["Brand"]);
});

test("an unknown icon name is reported and never another glyph", () => {
  const node = tree("flutter", "widgets.Icon", { icon: "Icons.no_such_icon" });
  assert.equal(node.symbol, undefined);
  assert.deepEqual(node.unresolvedStyle.map(({ reason }) => reason), ["The argument icon of widgets.Icon is not converted"]);
});

test("a plain icon name on a control becomes the icon in its slot", () => {
  const label = tree("ios", "Label", { _: "Favorites", systemImage: "heart.fill" });
  assert.deepEqual(label.control.slots, { icon: ["root.0"], label: ["root.1"] });
  assert.deepEqual(label.children[0].symbol, { set: "sf-symbols", name: "heart.fill" });
  assert.deepEqual(texts(label), ["Favorites"]);
  const button = tree("gtk", "GtkButton", { "icon-name": "list-add-symbolic" });
  assert.equal(button.children[0].symbol.name, "list-add-symbolic");
  assert.equal(tree("winui", "AppBarButton", { Icon: "Accept", Label: "Done" }).children[0].symbol.name, "Accept");
});

test("an icon name on a class without a control never stops the conversion", () => {
  // docs.gtk.org StackPage:icon-name: the switcher shows it, the page itself does not.
  const page = tree("gtk", "GtkStackPage", { "icon-name": "go-next-symbolic", child: { type: "GtkLabel", arguments: { label: "inside" } } });
  assert.deepEqual(texts(page), ["inside"]);
  assert.equal(page.unresolvedStyle, undefined);
  // docs.gtk.org IconPaintable:icon-name: "The icon name that was chosen during lookup."
  assert.equal(tree("gtk", "GtkIconPaintable", { "icon-name": "go-next-symbolic" }).symbol.name, "go-next-symbolic");
  const [open] = tree("gtk", "GtkFixed", { "icon-name": "go-next-symbolic" }).unresolvedStyle;
  assert.match(open.reason, /argument icon-name of GtkFixed/);
});

test("an SF Symbol keeps its variable value and is asked from the system", () => {
  const wifi = tree("ios", "SwiftUI.Image", { systemName: "wifi", variableValue: 0.4 });
  assert.deepEqual(wifi.symbol, { set: "sf-symbols", name: "wifi" });
  assert.equal(styles(wifi).symbolVariableValue, 0.4);
  assert.deepEqual(tree("macos", "AppKit.NSImageView", { image: { type: "NSImage", arguments: { systemSymbolName: "gear" } } }).symbol, {
    set: "sf-symbols",
    name: "gear",
  });
});

test("an image source reaches the image, through its provider", () => {
  const source = (node) => [node.role, node.props.src.value];
  const asset = { type: "painting.AssetImage", arguments: { assetName: "images/logo.png" } };
  assert.deepEqual(source(tree("flutter", "widgets.Image", { image: asset })), ["image", "images/logo.png"]);
  assert.deepEqual(
    source(tree("flutter", "widgets.Image", { image: { type: "painting.ResizeImage", arguments: { imageProvider: asset, width: 20 } } })),
    ["image", "images/logo.png"],
  );
  assert.deepEqual(source(tree("react-native", "Image", { source: { type: "ImageSource", arguments: { uri: "https://example.com/a.png" } } })), [
    "image",
    "https://example.com/a.png",
  ]);
  assert.deepEqual(source(tree("winui", "BitmapIcon", { UriSource: "ms-appx:///a.png" })), ["image", "ms-appx:///a.png"]);
});

test("rich text keeps its spans in the line", () => {
  const span = { type: "painting.TextSpan", arguments: { text: "bold", children: [{ type: "TextSpan", arguments: { text: "er" } }] } };
  const node = tree("flutter", "widgets.RichText", { text: { type: "painting.TextSpan", arguments: { text: "a ", children: [span] } } });
  assert.deepEqual(texts(node), ["a ", "bold", "er"]);
  assert.equal(styles(node.children[0]).display, "inline");
});

test("only the child that shows is in the picture", () => {
  // IndexedStack: "The displayed child is the one with the given index." Null shows none.
  assert.deepEqual(texts(tree("flutter", "widgets.IndexedStack", { index: 1, children: ["a", "b", "c"] })), ["b"]);
  assert.deepEqual(texts(tree("flutter", "widgets.IndexedStack", { index: null, children: ["a"] })), []);
  assert.deepEqual(texts(tree("flutter", "widgets.Visibility", { child: "a", replacement: "b" })), ["a"]);
  assert.deepEqual(texts(tree("flutter", "widgets.Visibility", { visible: false, child: "a", replacement: "b" })), ["b"]);
  const fade = { firstChild: "a", secondChild: "b", crossFadeState: "CrossFadeState.showSecond" };
  assert.deepEqual(texts(tree("flutter", "widgets.AnimatedCrossFade", fade)), ["b"]);
});

test("named children stand in the order of the screen", () => {
  assert.deepEqual(texts(tree("flutter", "widgets.NavigationToolbar", { trailing: "c", leading: "a", middle: "b" })), ["a", "b", "c"]);
  const delegate = { type: "widgets.SliverChildListDelegate", arguments: { children: ["a", "b"] } };
  assert.deepEqual(texts(tree("flutter", "widgets.ListView", { childrenDelegate: delegate })), ["a", "b"]);
  assert.deepEqual(texts(tree("gtk", "GtkCenterBox", { "end-widget": "c", "center-widget": "b", "start-widget": "a" })), ["a", "b", "c"]);
});

test("an emitter layer becomes a particle system", () => {
  const cell = {
    type: "CAEmitterCell",
    arguments: { birthRate: 20, lifetime: 2, velocity: 50, emissionLongitude: -Math.PI / 2, emissionRange: Math.PI / 2, color: [255, 0, 0, 255], alphaSpeed: -0.5, contents: { width: 12, height: 6 }, contentsScale: 2 },
  };
  const node = tree("ios", "QuartzCore.CAEmitterLayer", {
    emitterCells: [cell], emitterPosition: [100, 10], emitterShape: "circle", emitterSize: [30, 0], birthRate: 2, seed: 7,
  });
  // "birthRate: a multiplier applied to the cell-defined birth rate"; the circle has the
  // radius `emitterSize.width`.
  assert.deepEqual(node.particles, {
    x: 100, y: 10, shape: "ellipse", width: 60, height: 60, seed: 7,
    cells: [{ rate: 40, lifetime: 2, speed: 50, spin: 0, scale: 1, width: 6, height: 3, color: [1, 0, 0, 1], direction: -90, cone: 90, colorSpeed: [0, 0, 0, -0.5] }],
  });
  // Without the file of the picture a particle is a box of its color.
  assert.deepEqual(node.unresolvedStyle.map(({ reason }) => reason), ["The argument contents of QuartzCore.CAEmitterLayer is not converted"]);
});

test("a particle has the picture, the depth and the cells of its emitter", () => {
  const cell = (more) => ({ type: "CAEmitterCell", arguments: { birthRate: 2, lifetime: 1, velocity: 40, contents: { asset: "spark.png", width: 16, height: 8 }, ...more } });
  const inner = cell({ contentsRect: [0.5, 0, 0.5, 1], magnificationFilter: "nearest", minificationFilter: "trilinear" });
  const layer = {
    emitterPosition: [100, 10], emitterShape: "cuboid", emitterSize: [30, 20], emitterDepth: 10, emitterZPosition: 5, emitterMode: "points",
    renderMode: "additive", preservesDepth: true, birthRate: 3, velocity: 2, lifetime: 0.5, scale: 4, spin: 3,
    emitterCells: [cell({ emissionLatitude: Math.PI / 4, zAcceleration: 7, spin: Math.PI, minificationFilterBias: 1, emitterCells: [inner] })],
  };
  const { particles, unresolvedStyle } = tree("ios", "QuartzCore.CAEmitterLayer", layer);
  assert.equal(unresolvedStyle, undefined);
  const { cells: [outer], ...system } = particles;
  assert.deepEqual(system, { x: 100, y: 10, z: 5, shape: "box", width: 30, height: 20, depth: 10, on: "corners", additive: true, facesViewer: true, seed: 0 });
  assert.deepEqual([outer.elevation, outer.accelerationZ, outer.rate, outer.spin, outer.scale], [-45, 7, 6, 540, 4]);
  assert.deepEqual(outer.picture, { image: { kind: "asset", asset: "spark.png" } });
  // The layer's speed and lifetime reach the inner cell, its birth rate and scale do not.
  const [{ rate, lifetime, speed, scale, picture }] = outer.cells;
  assert.deepEqual([rate, lifetime, speed, scale], [2, 0.5, 80, 1]);
  assert.deepEqual(picture, { image: { kind: "asset", asset: "spark.png" }, part: [0.5, 0, 0.5, 1], pixels: [16, 8], enlarged: "none", reduced: "medium" });
  // On macOS a layer's y axis points up unless it says otherwise.
  const reasons = (more) => (tree("macos", "QuartzCore.CAEmitterLayer", { ...layer, ...more }).unresolvedStyle ?? []).length;
  assert.deepEqual([reasons({}), reasons({ yAxis: "down" })], [1, 0]);
});

test("arguments fill the places of a control", () => {
  const slots = (node) => Object.fromEntries(Object.entries(node.control.slots ?? {}).map(([slot, ids]) => [slot, node.children.filter(({ id }) => ids.includes(id)).flatMap(texts)]));
  const icon = (name) => ({ type: "widgets.Icon", arguments: { icon: name } });
  // `InputDecoration` holds what a Material text field shows around its text.
  const field = tree("flutter", "material.TextField", {
    decoration: { type: "material.InputDecoration", arguments: { labelText: "Name", hintText: "Ada", prefixIcon: icon("Icons.person"), errorText: "Required" } },
  });
  assert.equal(field.control.slots["leading-icon"].length, 1);
  assert.deepEqual(slots(field).label, ["Name"]);
  assert.deepEqual(field.control.state, ["error"]);
  assert.deepEqual(slots(tree("flutter", "material.AboutDialog", { applicationName: "App", applicationVersion: "1.2" })), { title: ["App"], version: ["1.2"] });
  assert.deepEqual(slots(tree("gtk", "GtkAlertDialog", { message: "Delete?", detail: "Forever", buttons: ["Cancel", "Delete"] })), {
    actions: ["Cancel", "Delete"], text: ["Forever"], title: ["Delete?"],
  });
  assert.equal(tree("gtk", "GtkAlertDialog", { buttons: ["OK"] }).children[0].control.look, "adwaita");
  assert.deepEqual(slots(tree("gtk", "GtkEntry", { buffer: { type: "GtkEntryBuffer", arguments: { text: "abc" } } })), { text: ["abc"] });
});

test("the selected item of a control is marked", () => {
  const states = (node) => node.children.map(({ control }) => control?.state ?? []);
  const item = (label) => ({ type: "widgets.BottomNavigationBarItem", arguments: { label, icon: { type: "Icon", arguments: { icon: "Icons.home" } }, activeIcon: { type: "Icon", arguments: { icon: "Icons.star" } } } });
  const bar = tree("flutter", "material.BottomNavigationBar", { items: [item("a"), item("b")], currentIndex: 1 });
  assert.deepEqual(states(bar), [[], ["selected"]]);
  // `activeIcon`: "An alternative icon displayed when this bottom navigation item is selected."
  assert.deepEqual(bar.children.map(({ children }) => children[0].symbol.name), ["home", "star"]);
  const segments = ["day", "week"].map((value) => ({ type: "material.ButtonSegment", arguments: { value, label: value } }));
  assert.deepEqual(states(tree("flutter", "material.SegmentedButton", { segments, selected: ["week"] })), [[], ["selected"]]);
  assert.deepEqual(states(tree("flutter", "cupertino.CupertinoSegmentedControl", { children: { a: "A", b: "B" }, groupValue: "a" })), [["selected"], []]);
  const apple = tree("ios", "UIKit.UISegmentedControl", { items: ["A", "B"], selectedSegmentIndex: 1 });
  assert.deepEqual(apple.children.map(({ control }) => [control.kind, control.look, control.state]), [["segment", "uikit", undefined], ["segment", "uikit", ["selected"]]]);
  const radio = (groupValue) => tree("flutter", "material.Radio", { value: "a", groupValue, onChanged: "f" }).control.state;
  assert.deepEqual([radio("a"), radio("b")], [["checked"], undefined]);
});

test("a closed list shows the chosen item", () => {
  const items = ["en", "ko"].map((value) => ({ type: "material.DropdownMenuItem", arguments: { value, child: value.toUpperCase() } }));
  assert.deepEqual(texts(tree("flutter", "material.DropdownButton", { items, value: "ko", hint: "Language" })), ["Language", "KO"]);
  const model = { type: "GtkStringList", arguments: { strings: ["one", "two"] } };
  assert.deepEqual(texts(tree("gtk", "GtkDropDown", { model, selected: 1 })), ["two"]);
});

test("a data table has a header row and its cells", () => {
  const columns = ["Name", "Age"].map((label) => ({ type: "material.DataColumn", arguments: { label } }));
  const cell = (child) => ({ type: "material.DataCell", arguments: { child } });
  const rows = [{ type: "material.DataRow", arguments: { cells: [cell("Ada"), cell("36")], selected: true } }];
  const node = tree("flutter", "material.DataTable", { rows, columns });
  assert.deepEqual(node.children.map(({ control }) => [control.kind, control.variant, control.state]), [
    ["table-row", "header", undefined],
    ["table-row", undefined, ["selected"]],
  ]);
  assert.deepEqual(texts(node), ["Name", "Age", "Ada", "36"]);
});

test("a GTK scale writes its number where the app asks for it", () => {
  const scale = (more) => tree("gtk", "GtkScale", { value: 0.4, ...more }).control;
  const shown = (more) => texts(tree("gtk", "GtkScale", { value: 0.4, ...more }));
  // GTK draws no number unless `draw-value` is set, and one decimal unless `digits` is.
  assert.deepEqual([scale({ digits: 2 }).variant, shown({ digits: 2 })], [undefined, []]);
  assert.deepEqual([scale({ "draw-value": true }).variant, shown({ "draw-value": true })], ["value-top", ["0.4"]]);
  const left = { "draw-value": true, digits: 2, "value-pos": "GTK_POS_LEFT" };
  assert.deepEqual([scale(left).variant, scale(left).numbers, shown(left)], ["value-left", { value: 0.4 }, ["0.40"]]);
});

test("a picture shows an icon at the size it was looked up for, an image at its own", () => {
  const paintable = { type: "GtkIconPaintable", arguments: { "icon-name": "mail-unread-symbolic", size: 48 } };
  const sizeIn = (type) => tree("gtk", type, { paintable }).style.filter(({ property }) => property === "fontSize").map(({ value }) => value.value);
  assert.deepEqual([sizeIn("GtkPicture"), sizeIn("GtkImage")], [[48], [16]]);
});

test("a GTK range grows from its other end when it is inverted", () => {
  const drawn = (type, given) => tree("gtk", type, { value: 0.4, ...given }).control;
  for (const type of ["GtkScale", "GtkLevelBar", "GtkCellRendererProgress"]) {
    assert.equal(drawn(type, { inverted: true }).numbers.inverted, 1, type);
    assert.equal(drawn(type, { inverted: false }).numbers.inverted, undefined, type);
  }
  assert.deepEqual(["horizontal", "vertical"].map((orientation) => drawn("GtkScale", { orientation }).variant), [undefined, "vertical"]);
});

test("the marks of a GTK scale are numbers of the slider, and their texts its slots", () => {
  const mark = (value, position, label) => ({ type: "mark", arguments: { value, position, label } });
  const read = (...marks) => tree("gtk", "GtkScale", { value: 0.4, marks });
  const scale = read(mark(0, "bottom", "Low"), mark(1, "GTK_POS_RIGHT"), mark(0.5, "top", "<b>Half</b>"));
  assert.deepEqual(scale.control.numbers, { value: 0.4, "mark-after-1": 0, "mark-after-2": 1, "mark-before-1": 0.5 });
  assert.deepEqual(texts(scale), ["Low", "Half"]);
  // A mark without a value or on no side of the scale is not guessed.
  for (const wrong of [mark(undefined, "top"), mark(0, "middle")]) assert.deepEqual(read(wrong).control.numbers, { value: 0.4 });
});

test("a GTK header names the column its table is sorted by", () => {
  const column = (title, more) => ({ type: "GtkTreeViewColumn", arguments: { title, ...more } });
  const numbers = (...columns) => tree("gtk", "GtkTreeView", { columns }).children[0].control.numbers;
  assert.equal(numbers(column("Name"), column("Size", { "sort-order": "descending" })), undefined);
  assert.deepEqual(numbers(column("Name"), column("Size", { "sort-indicator": true })), { ascending: 1 });
  assert.deepEqual(numbers(column("Name", { "sort-indicator": true, "sort-order": "descending" })), { descending: 0 });
  // The setting of the desktop turns the arrows around.
  const turned = { "gtk-alternative-sort-arrows": true, columns: [column("Name", { "sort-indicator": true })] };
  assert.deepEqual(tree("gtk", "GtkTreeView", turned).children[0].control.numbers, { descending: 0 });
});

test("a GTK stack switcher has a button for each page of its stack", () => {
  const page = (name, more) => ({ type: "GtkStackPage", arguments: { name, title: name.toUpperCase(), child: { type: "GtkLabel", arguments: { label: "inside" } }, ...more } });
  const pages = [page("one"), page("two", { "needs-attention": true })];
  const stack = { type: "GtkStack", arguments: { pages, "visible-child-name": "two" } };
  const node = tree("gtk", "GtkStackSwitcher", { stack });
  assert.deepEqual(texts(node), ["ONE", "TWO"]);
  assert.deepEqual(node.children.map(({ control }) => [control.kind, control.state, control.numbers]), [
    ["segment", undefined, undefined],
    ["segment", ["selected"], { attention: 1 }],
  ]);
});

test("a GTK inscription of one line is cut where the app says", () => {
  const cut = (more) => tree("gtk", "GtkInscription", { text: "Long", ...more });
  assert.deepEqual(styles(cut({ "text-overflow": "ellipsize-start" })), {
    overflowX: "hidden", overflowY: "hidden", whiteSpace: "nowrap", inlineTruncation: "ellipsis", truncationPosition: "start",
  });
  // Which of several lines is cut depends on the height, so that is reported.
  const lines = cut({ "text-overflow": "ellipsize-end", "nat-lines": 3 });
  assert.equal(lines.style, undefined);
  assert.match(lines.unresolvedStyle[0].reason, /text-overflow/);
});

test("every published icon name has a drawing", () => {
  for (const [table, set, prefix] of [
    ["flutter-material-icons", "flutter", "Icons."],
    ["cupertino-icons", "flutter", "CupertinoIcons."],
    ["material-symbols", "material-symbols", ""],
  ])
    for (const [name, points] of Object.entries(read(`rules/icons/${table}.v1.json`).icons)) {
      // `class` is a Dart keyword: the plain style is `class_`.
      if (points.startsWith("-")) continue;
      const icon = iconSymbol(set, prefix + name);
      assert.ok(icon?.symbol.glyph.families.length, `${set} ${name}`);
    }
});

test("no two tables say something about the same argument", () => {
  const { platforms: base } = read("rules/input/content.v1.json");
  // The tables are joined by platform, section, class and argument: a value at that place, or one
  // before it that is no table, comes from one file only. A section that is a list has the entries
  // of all files.
  const isTable = (value) => Boolean(value) && typeof value === "object" && !Array.isArray(value);
  const said = new Map();
  const add = (platforms, table) => {
    const claim = (value, place) => {
      // `$also` only says that a class has rules in another file too.
      if ((place.length === 2 && Array.isArray(value)) || place.at(-1) === "$also") return;
      const isJoined = isTable(value) && place.length < 4;
      const key = place.join(" ");
      assert.ok(!said.has(key) || (isJoined && said.get(key)), `${table}: ${key}`);
      said.set(key, isJoined);
      if (isJoined) for (const [name, inner] of Object.entries(value)) claim(inner, [...place, name]);
    };
    for (const [platform, sections] of Object.entries(platforms)) claim(sections, [platform]);
  };
  add(base, "content.v1.json");
  for (const [name, table] of conceptTables()) add(table.platforms, name);
});

test("every rule has one known action", () => {
  const actions = Object.keys(ACTIONS);
  for (const [platform, { types, kinds = {} }] of Object.entries(platforms))
    for (const [type, rules] of [...Object.entries(types), ...Object.entries(kinds)])
      for (const [name, rule] of Object.entries(rules)) {
        if (rule === null || name.startsWith("$")) continue;
        const named = isNaming(rule);
        assert.equal(actions.filter((action) => rule[action] !== undefined).length, named ? 0 : 1, `${platform} ${type} ${name}`);
      }
  assert.equal(contentRule("macos", "Image", "systemName").rule.symbol, "sf-symbols");
  assert.equal(contentRule("macos", "SwiftUICore.Image", "systemName").rule.symbol, "sf-symbols");
  assert.deepEqual(readContent({ platform: "plan9", type: "x", arguments: { a: 1 } }).rest, { a: 1 });
});

test("the orientation of a picture is the turn that brings its stored pixels upright", () => {
  // UIImage.Orientation.right: the pixels match the display after a turn by 90 degrees
  // clockwise. leftMirrored is Exif 5, a transpose: the turn to the right, then mirrored.
  const shown = (orientation) => {
    const image = { type: "UIKit.UIImage", arguments: { cgImage: "a.png", scale: 1, orientation } };
    const node = tree("ios", "UIKit.UIImageView", { image });
    assert.equal(node.unresolvedStyle, undefined);
    return styles(node).imageOrientation;
  };
  assert.deepEqual(["up", "right", "down", "left"].map(shown), ["none", "rotate-90", "rotate-180", "rotate-270"]);
  assert.deepEqual(["upMirrored", "leftMirrored"].map(shown), ["flip", "flip-rotate-90"]);
  // Two pixels to a point halve the size, for which the model has no property.
  const image = { type: "UIKit.UIImage", arguments: { cgImage: "a.png", scale: 2 } };
  assert.equal(tree("ios", "UIKit.UIImageView", { image }).unresolvedStyle.length, 1);
});
