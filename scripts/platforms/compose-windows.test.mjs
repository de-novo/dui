import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const convert = (widget, more = {}) => controlTree({ platform: "compose", location, ...widget, ...more }, convertElement);
const text = (value) => ({ type: "Text", arguments: { text: value } });
const box = (...content) => ({ type: "Box", arguments: { content } });
const view = (type, given = {}) => ({ type, arguments: given });
const reasons = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);
const styleOf = (node) => Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, value.unit === "percent" ? `${value.value}%` : (value.value ?? value)]));
/** The nodes of a tree with this tag. */
const all = (node, tag) => [...(node.tag === tag ? [node] : []), ...(node.children ?? []).flatMap((child) => all(child, tag))];
const words = (node) => (node.kind === "text" ? [node.parts[0].value] : (node.children ?? []).flatMap(words));

test("a dialog in a page stands in the middle of the screen, which it dims", () => {
  for (const type of ["AlertDialog", "BasicAlertDialog", "DatePickerDialog", "TimePickerDialog", "androidx.compose.ui.window.Dialog"]) {
    const [window] = convert(box(view(type))).children;
    const { position, topLayer, alignItems, justifyContent, background } = styleOf(window);
    assert.deepEqual([position, topLayer, alignItems, justifyContent, background], ["fixed", "painted", "center", "center", "#00000099"], type);
    assert.deepEqual(window.children.map(({ tag }) => tag), [type]);
  }
});

test("a component that is a dialog itself has no page behind it", () => {
  const node = convert(view("AlertDialog", { title: text("Delete?") }));
  assert.deepEqual([node.tag, node.control.kind], ["AlertDialog", "alert-dialog"]);
});

test("the buttons of a dialog stand in one order, whichever the app names first", () => {
  const buttons = { confirmButton: text("OK"), dismissButton: text("Cancel") };
  assert.deepEqual(words(convert(view("AlertDialog", buttons))), ["Cancel", "OK"]);
  assert.deepEqual(words(convert(view("AlertDialog", { dismissButton: buttons.dismissButton, confirmButton: buttons.confirmButton }))), ["Cancel", "OK"]);
});

const sheet = (state, given = {}) => box(text("Page"), view("ModalBottomSheet", { content: [text("Share")], ...(state && { sheetState: view("rememberModalBottomSheetState", state) }), ...given }));
const isLowered = (node) => all(node, "sheet place").map((place) => styleOf(place).maxHeight);

test("a modal sheet comes up to half of the screen, or whole when the state says so", () => {
  assert.deepEqual(isLowered(convert(sheet())), ["50%"]);
  assert.deepEqual(isLowered(convert(sheet({ currentValue: "SheetValue.PartiallyExpanded", skipPartiallyExpanded: true }))), ["50%"]);
  for (const state of [{ currentValue: "SheetValue.Expanded" }, { skipPartiallyExpanded: true }, { enabledValues: ["SheetValue.Hidden", "SheetValue.Expanded"] }]) {
    const node = convert(sheet(state));
    assert.deepEqual([isLowered(node), words(node)], [[], ["Page", "Share"]]);
  }
  for (const state of [{ currentValue: "SheetValue.Hidden" }, { isVisible: false }]) assert.deepEqual(words(convert(sheet(state))), ["Page"]);
  assert.deepEqual(isLowered(convert(sheet({ isVisible: true }))), ["50%"]);
});

test("the calls of a state object say where it stands", () => {
  const called = (name) => convert(box(view("ModalBottomSheet", { content: [text("Share")], sheetState: { ...view("rememberModalBottomSheetState"), calls: [{ name }] } })));
  assert.deepEqual([isLowered(called("expand")), isLowered(called("partialExpand")), words(called("hide"))], [[], ["50%"], []]);
});

test("the scrim has the color of the app, of its theme or black", () => {
  const scrim = (given, scheme) => {
    const content = sheet(undefined, given);
    const node = convert(scheme ? view("MaterialTheme", { colorScheme: view("lightColorScheme", scheme), content }) : content);
    const [window] = all(node, "overlay");
    return [styleOf(window).background, reasons(window)];
  };
  assert.deepEqual(scrim(), ["#00000052", []]);
  assert.deepEqual(scrim({ scrimColor: "#11223344" }), ["#11223344", []]);
  assert.deepEqual(scrim({}, { scrim: "#102030" }), ["#10203052", []]);
  assert.deepEqual(scrim({ scrimColor: "brand" }), [undefined, ["The color scrimColor of ModalBottomSheet is not known"]]);
});

const scaffold = (state, given = {}) => view("BottomSheetScaffold", { content: text("Map"), sheetContent: [text("Places")], ...(state && { scaffoldState: view("rememberBottomSheetScaffoldState", { bottomSheetState: view("rememberStandardBottomSheetState", state) }) }), ...given });

test("the sheet of a scaffold looks out by its peek height until it is open", () => {
  const heights = (node) => all(node, "sheet place").map((place) => styleOf(place).maxHeight);
  assert.deepEqual(heights(convert(scaffold())), [56]);
  assert.deepEqual(heights(convert(scaffold({ initialValue: "SheetValue.PartiallyExpanded" }, { sheetPeekHeight: { value: 120, unit: "dp" } }))), [120]);
  assert.deepEqual(heights(convert(scaffold({ currentValue: "SheetValue.Expanded" }))), []);
  assert.deepEqual(words(convert(scaffold({ currentValue: "SheetValue.Hidden" }))), ["Map"]);
  assert.deepEqual(reasons(convert(scaffold(undefined, { sheetPeekHeight: "peek" }))), ["The height sheetPeekHeight of BottomSheetScaffold is not a length in dp"]);
});

test("the sheet of a scaffold has the look that the scaffold names", () => {
  const [plain] = all(convert(scaffold(undefined, { sheetDragHandle: null })), "BottomSheet");
  assert.equal(plain.control.variant, "plain");
});

const drawer = (state) => view("ModalNavigationDrawer", { drawerContent: view("ModalDrawerSheet", { content: [text("Mail")] }), content: text("Inbox"), drawerState: state });

test("an open drawer lies over a dimmed page", () => {
  const closed = { initialValue: "DrawerValue.Closed" };
  const open = convert(drawer({ ...view("rememberDrawerState", closed), calls: [{ name: "open" }] }));
  assert.deepEqual(open.children.map(({ tag }) => tag), ["Text", "scrim", "overlay"]);
  assert.equal(styleOf(open.children[1]).background, "#00000052");
  assert.deepEqual(convert(drawer(view("rememberDrawerState", closed))).children.map(({ tag }) => tag), ["Text"]);
});

const menu = (given = {}, type = "DropdownMenu") => view(type, { content: [view("DropdownMenuItem", { text: text("One") })], ...given });

test("a menu shows only while it is open, next to the view around it", () => {
  assert.deepEqual(words(convert(box(text("Open"), menu({ expanded: false })))), ["Open"]);
  const node = convert(box(text("Open"), menu({ expanded: true })));
  assert.deepEqual([styleOf(node).anchorName, styleOf(node).anchorScope], ["--menu-anchor", "--menu-anchor"]);
  const { placementAnchor, placementArea, placementMarginTop, placementMarginLeft } = styleOf(node.children[1]);
  assert.deepEqual([placementAnchor, placementArea, placementMarginTop, placementMarginLeft], ["--menu-anchor", "block-end span-inline-end", 48, 8]);
  const unknown = convert(box(menu())).children[0];
  assert.deepEqual([words(unknown), reasons(unknown)], [[], ["Whether DropdownMenu is open is not known"]]);
});

test("the menu of a field opens with the box around it, as wide as that", () => {
  const field = (expanded) => convert(view("ExposedDropdownMenuBox", { expanded, content: [text("Tea"), menu({}, "ExposedDropdownMenu")] }));
  assert.deepEqual(words(field(false)), ["Tea"]);
  assert.equal(styleOf(field(true).children[1]).placementArea, "block-end center");
});

test("a menu in a part of a control stands next to the only other view there", () => {
  const bar = (...others) => convert(view("TopAppBar", { title: text("Page"), actions: [...others, menu({ expanded: true })] }));
  const [opener] = all(bar(text("More")), "opener");
  assert.deepEqual([styleOf(opener).anchorName, words(opener)], ["--menu-anchor", ["More"]]);
  const [open] = all(bar(text("Search"), text("More")), "DropdownMenu");
  assert.deepEqual(reasons(open), ["The place of DropdownMenu depends on the views beside it in TopAppBar"]);
});

const rail = (state, given = {}) => box(view("ModalWideNavigationRail", { header: text("Menu"), content: [text("Home")], ...(state && { state: { ...view("rememberWideNavigationRailState"), ...state } }), ...given }));

test("a modal rail is a rail of the page until it is expanded over it", () => {
  const variants = (node) => ["WideNavigationRail", "ModalWideNavigationRail"].map((type) => all(node, type).map((one) => [one.control.variant, words(one)]));
  assert.deepEqual(variants(convert(rail())), [[["wide", ["Home", "Menu"]]], []]);
  assert.deepEqual(variants(convert(rail(undefined, { hideOnCollapse: true }))), [[], []]);
  const open = { calls: [{ name: "expand" }] };
  assert.deepEqual(variants(convert(rail(open))), [[["wide", ["Menu"]]], [["wide-modal", ["Home", "Menu"]]]]);
  assert.deepEqual(variants(convert(rail(open, { hideOnCollapse: true }))), [[], [["wide-modal", ["Home", "Menu"]]]]);
});

test("a call that toggles a rail starts from the value that it has", () => {
  const states = (...names) => convert(box({ type: "WideNavigationRail", arguments: { state: { ...view("rememberWideNavigationRailState"), calls: names.map((name) => ({ name })) } } })).children[0].control.state;
  assert.deepEqual([states("toggle"), states("toggle", "toggle"), states("expand", "toggle"), states("expand"), states("expand", "collapse")], [["expanded"], undefined, undefined, ["expanded"], undefined]);
});

const search = (type, state, given = {}) => view(type, { ...(state && { state: view("rememberSearchBarState", state) }), content: text("Tea shops"), ...given });
const closedBar = view("SearchBar", { state: view("rememberSearchBarState") });

test("an expanded search bar shows only while its state is expanded", () => {
  const shown = (state) => all(convert(box(search("ExpandedFullScreenSearchBar", state))), "ExpandedFullScreenSearchBar").length;
  assert.equal(shown({}), 0);
  assert.equal(shown({ progress: 0.02 }), 0);
  assert.equal(shown({ initialValue: "SearchBarValue.Expanded" }), 1);
  assert.equal(shown({ initialValue: "SearchBarValue.Expanded", currentValue: "SearchBarValue.Collapsed" }), 0);
  const open = convert(box(search("ExpandedFullScreenSearchBar", { currentValue: "SearchBarValue.Expanded" })));
  assert.deepEqual(all(open, "ExpandedFullScreenSearchBar").flatMap(reasons), []);
  assert.match(reasons(convert(box(search("ExpandedFullScreenSearchBar"))).children[0])[0], /is open is not known/);
  assert.match(all(convert(box(search("ExpandedFullScreenSearchBar", { progress: 0.5 }))), "ExpandedFullScreenSearchBar").flatMap(reasons)[0], /on its way/);
});

test("a docked search view stands over its bar, from the top of it down", () => {
  const node = convert(box(closedBar, search("ExpandedDockedSearchBar", { initialValue: "SearchBarValue.Expanded" })));
  const [bar, place] = node.children;
  const { anchorName, placementAnchor, placementArea, width } = { ...styleOf(bar), ...styleOf(place) };
  assert.deepEqual([anchorName, placementAnchor, placementArea, width], ["--search-bar", "--search-bar", "span-block-end center", "100%"]);
  assert.match(all(convert(box(search("ExpandedDockedSearchBar", { currentValue: "Expanded" }))), "ExpandedDockedSearchBar").flatMap(reasons)[0], /views beside it/);
  // The one with a gap dims the page.
  const dimmed = convert(box(closedBar, search("ExpandedDockedSearchBarWithGap", { initialValue: "SearchBarValue.Expanded" })));
  assert.equal(styleOf(dimmed.children[1].children[0]).background, "#00000052");
});

test("a docked search view stands over the search bar inside a bar of the page", () => {
  const top = view("AppBarWithSearch", { state: view("rememberSearchBarState"), inputField: view("SearchBarDefaults.InputField") });
  const node = convert(box(top, search("ExpandedDockedSearchBar", { initialValue: "SearchBarValue.Expanded" })));
  const [opener] = node.children[0].children;
  assert.deepEqual([styleOf(opener).anchorName, styleOf(opener).width, styleOf(opener.children[0]).width], ["--search-bar", 360, "100%"]);
  assert.equal(opener.children[0].control.kind, "search-field");
  assert.deepEqual(reasons(node.children[1].children[0]), []);
});
