import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { controlParts, splitFacts } from "./parts.mts";
import { bindingFor, controlTree } from "./controls.mjs";
import { nativeAliases, nativeBundles } from "./inputs.mts";

const read = (path) =>
  JSON.parse(readFileSync(new URL(`../../rules/${path}`, import.meta.url), "utf8"));
const table = read("input/control-parts.v1.json");
const shared = read("control-parts.v1.json");
const location = { file: "main.dart", line: 1, column: 1, start: 0, end: 1 };
const from = { syntax: "inline", text: "part", location };
const RED = [255, 0, 0, 255];
const BLUE = [0, 0, 255, 255];
const icon = { type: "widgets.Icon", arguments: { icon: "Icons.add" } };

/** The element of a Flutter widget with these style inputs, from `[path, value, state]`. */
const built = (type, given, ...inputs) => {
  const facts = inputs.map(([path, value, state]) => ({
    platform: "Flutter",
    path: `material.${path}`,
    value,
    from,
    ...(state && { state }),
  }));
  return controlTree(
    { platform: "flutter", type: `material.${type}`, arguments: given, facts, location },
    convertElement,
  );
};
const said = ({ control }) =>
  (control.parts ?? []).map(({ part, state = [], style }) =>
    [part, ...state, ...style.map(({ property, value }) => `${property} ${value.value}`)].join(" "),
  );
/** What counts in the end: the last one for each part. */
const last = (element) =>
  Object.fromEntries(
    (element.control.parts ?? []).map(({ part, style }) => [part, style.at(-1).value.value]),
  );

test("a color for the whole slider reaches its parts, and one for a part is stronger", () => {
  const slider = (...inputs) => last(built("Slider", { value: 0.5, onChanged: true }, ...inputs));
  assert.deepEqual(slider(["Slider.activeColor", RED]), {
    "active-track": "#ff0000ff",
    tick: "#ff0000ff",
    thumb: "#ff0000ff",
    "value-label": "#ff0000ff",
    "state-layer": "#ff00001f",
  });
  assert.equal(slider(["Slider.thumbColor", BLUE], ["Slider.activeColor", RED]).thumb, "#0000ffff");
  assert.equal(
    slider(["Slider.activeColor", RED], ["SliderThemeData.thumbColor", BLUE]).thumb,
    "#ff0000ff",
  );
  const off = built(
    "Slider",
    { value: 0.5, onChanged: null },
    ["Slider.activeColor", RED],
    ["SliderThemeData.disabledThumbColor", BLUE],
  );
  assert.deepEqual(last(off), { thumb: "#0000ffff" });
});

test("a list row hands the colors of its switch to the switch", () => {
  const row = built(
    "SwitchListTile",
    { value: true, onChanged: true, title: "A" },
    ["SwitchListTile.activeTrackColor", RED],
    ["ListTileThemeData.textColor", BLUE],
  );
  assert.equal(last(row).title, "#0000ffff");
  assert.equal(last(row).track, undefined);
  const inner = row.children.find(({ control }) => control?.kind === "switch");
  assert.deepEqual(said(inner), ["track background #ff0000ff"]);
});

test("a chosen list tile takes the color for that alone, and one that is off takes none", () => {
  const colors = (states, ...inputs) =>
    last(built("ListTile", { leading: icon, title: "A", ...states }, ...inputs));
  const given = [
    ["ListTile.selectedColor", RED],
    ["ListTile.iconColor", BLUE],
    ["ListTile.textColor", BLUE],
  ];
  assert.deepEqual(colors({}, ...given), {
    title: "#0000ffff",
    "supporting-text": "#0000ffff",
    leading: "#0000ffff",
    trailing: "#0000ffff",
    arrow: "#0000ffff",
  });
  assert.deepEqual(colors({ selected: true }, ...given), {
    title: "#ff0000ff",
    "supporting-text": "#ff0000ff",
    leading: "#ff0000ff",
    trailing: "#ff0000ff",
  });
  assert.deepEqual(colors({ enabled: false }, ...given), {});
  // The theme comes after both inputs of the tile.
  assert.equal(
    colors({ selected: true }, given[0], ["ListTileThemeData.selectedColor", BLUE]).title,
    "#ff0000ff",
  );
});

test("a chosen list tile keeps the size of its title style, and not the color", () => {
  const style = { color: { value: RED }, fontSize: { value: 20, unit: "dp" } };
  const title = (states) =>
    said(built("ListTile", { title: "A", ...states }, ["ListTile.titleTextStyle", style]));
  assert.deepEqual(title({}), [
    "title fontWeight 400 letterSpacing 0 lineHeight normal color #ff0000ff fontSize 20",
  ]);
  assert.deepEqual(title({ selected: true }), [
    "title fontWeight 400 letterSpacing 0 lineHeight normal fontSize 20",
  ]);
});

test("a text style that replaces the one of the look keeps nothing of it", () => {
  const bold = { fontWeight: { value: 700 } };
  assert.deepEqual(said(built("ListTile", { title: "A" }, ["ListTile.titleTextStyle", bold])), [
    "title fontSize 14 letterSpacing 0 lineHeight normal fontWeight 700",
  ]);
  // One of a chip itself changes that of its theme, which takes the place of the one of the look.
  const chip = (path) => said(built("Chip", { label: "A" }, [path, bold]));
  assert.deepEqual(chip("Chip.labelStyle"), ["label fontWeight 700"]);
  assert.deepEqual(chip("ChipThemeData.labelStyle"), [
    "label fontSize 14 letterSpacing 0 lineHeight normal fontWeight 700",
  ]);
  const decoration = { type: "material.InputDecoration", arguments: { prefixText: "$" } };
  const field = built("TextField", { decoration }, ["InputDecoration.prefixStyle", bold]);
  assert.deepEqual(said(field), [
    "prefix fontSize 14 letterSpacing 0.25 lineHeight 1.43 fontWeight 700",
  ]);
});

test("the text style of a button reaches its label, whose color the button decides", () => {
  const style = { color: { value: RED }, fontSize: { value: 20, unit: "dp" } };
  const button = built("TextButton", { child: "A", onPressed: true }, [
    "ButtonStyle.textStyle",
    style,
  ]);
  assert.deepEqual(said(button), [
    "label fontWeight 400 letterSpacing 0 lineHeight normal fontSize 20",
  ]);
  assert.equal(button.style, undefined);
});

test("the outline of a switch is that of its track, one dp inside of its edge", () => {
  const edge = built(
    "Switch",
    { value: false, onChanged: true },
    ["Switch.trackOutlineColor", RED],
    ["Switch.trackOutlineWidth", { value: 4, unit: "dp" }],
  );
  assert.deepEqual(said(edge), [
    "track outlineColor #ff0000ff outlineStyle solid",
    "track outlineWidth 4 outlineOffset -3",
  ]);
});

test("a color of icons does not reach a text in the same place", () => {
  const row = (leading) =>
    Object.keys(last(built("ListTile", { leading, title: "A" }, ["ListTile.iconColor", RED])));
  assert.deepEqual(row("B"), ["arrow"]);
  assert.deepEqual(row(icon), ["leading", "arrow"]);
});

test("an item gets the style of its own state from the control around it", () => {
  const bar = built(
    "ToggleButtons",
    { isSelected: [true, false], onPressed: true, children: ["A", "B"] },
    ["ToggleButtonsThemeData.selectedColor", RED],
    ["ToggleButtons.color", BLUE],
  );
  assert.deepEqual(said(bar), []);
  assert.deepEqual(bar.children.map(said), [["item color #ff0000ff"], ["item color #0000ffff"]]);
  const off = built(
    "ToggleButtons",
    { isSelected: [true, false], onPressed: null, children: ["A", "B"] },
    ["ToggleButtons.selectedColor", RED],
    ["ToggleButtons.disabledColor", BLUE],
  );
  assert.deepEqual(off.children.map(said), [["item color #0000ffff"], ["item color #0000ffff"]]);
});

test("a value for the items of a control that cannot be read is reported once", () => {
  const destinations = ["A", "B"].map((label) => ({
    type: "material.NavigationDestination",
    arguments: { label },
  }));
  const bar = built("NavigationBar", { selectedIndex: 0, destinations }, [
    "NavigationBar.indicatorShape",
    { type: "Odd" },
  ]);
  assert.deepEqual(
    bar.unresolvedStyle.map(({ reason }) => reason),
    ["Unresolved native style value or unit"],
  );
});

test("the colors of Compose count in the states that they name", () => {
  const compose = (type, given, colors, ...members) => {
    const facts = members.map(([name, value]) => ({
      platform: "Compose",
      path: `androidx.compose.material3.${colors}.${name}`,
      value,
      from,
    }));
    return controlTree(
      { platform: "compose", type, arguments: given, facts, location },
      convertElement,
    );
  };
  const green = [0, 255, 0, 255];
  const both = [
    ["checkedThumbColor", RED],
    ["uncheckedThumbColor", BLUE],
    ["disabledCheckedTrackColor", green],
    ["uncheckedBorderColor", green],
  ];
  assert.deepEqual(said(compose("Switch", { checked: true }, "SwitchColors", ...both)), [
    "thumb background #ff0000ff",
  ]);
  assert.deepEqual(said(compose("Switch", { checked: false }, "SwitchColors", ...both)), [
    "thumb background #0000ffff",
    "track outlineColor #00ff00ff",
  ]);
  assert.deepEqual(
    said(compose("Switch", { checked: true, enabled: false }, "SwitchColors", ...both)),
    ["track background #00ff00ff"],
  );
  // Keep the whole result from before the Rust migration, including the source of the winning paint.
  const disabled = {
    kind: "element",
    id: "root",
    tag: "Switch",
    location,
    control: {
      kind: "switch",
      look: "compose",
      state: ["disabled", "checked"],
      parts: [{ part: "track", style: [{ property: "background", value: { kind: "color", value: "#00ff00ff" }, from }] }],
    },
  };
  assert.deepEqual(compose("Switch", { checked: true, enabled: false }, "SwitchColors", ...both), disabled);
  assert.deepEqual(compose("Switch", { enabled: false, checked: true }, "SwitchColors", ...both.toReversed()), disabled);
  const partly = compose(
    "TriStateCheckbox",
    { state: "Indeterminate", enabled: false },
    "CheckboxColors",
    ["disabledIndeterminateBoxColor", RED],
    ["disabledCheckedBoxColor", BLUE],
  );
  assert.deepEqual(said(partly), ["box background #ff0000ff"]);
});

/** What the inputs of UIKit say of the parts of a control: `[path, value, state]`. */
const uikit = (control, ...inputs) =>
  controlParts(
    {
      platform: "ios",
      ...control,
      facts: inputs.map(([path, value, state]) => ({
        platform: "iOS",
        path: `UIKit.${path}`,
        value,
        from,
        ...(state && { state }),
      })),
    },
    convertElement,
  );
const inkOf = ({ parts }) => parts.map(({ part, style }) => [part, style.at(-1).value.value]);
const ink = (value) => ({ foregroundColor: { value } });

test("the normal state of UIKit holds always and gives way to the state of the control", () => {
  const bar = (selected) => {
    const child = { control: { kind: "segment", state: selected ? ["selected"] : [] } };
    const facts = [
      ["selected", RED],
      ["normal", BLUE],
    ].map(([state, value]) => ({
      platform: "iOS",
      path: "UIKit.UISegmentedControl.setTitleTextAttributes(_:for:)",
      value: ink(value),
      from,
      state,
    }));
    controlParts({ platform: "ios", kind: "segmented-control", facts }, convertElement, [child]);
    return inkOf(child.control).at(-1);
  };
  assert.deepEqual(bar(true), ["label", "#ff0000ff"]);
  assert.deepEqual(bar(false), ["label", "#0000ffff"]);
});

test("the attributes of a large title are for a part of their own", () => {
  const bar = uikit(
    { kind: "navigation-bar" },
    ["UINavigationBar.titleTextAttributes", ink(RED)],
    ["UINavigationBar.largeTitleTextAttributes", ink(BLUE)],
  );
  assert.deepEqual(inkOf(bar), [
    ["title", "#ff0000ff"],
    ["large-title", "#0000ffff"],
  ]);
  assert.deepEqual(bar.open, []);
});

test("the dots of a page control have a color each, for the chosen one and the others", () => {
  const dots = uikit(
    { kind: "page-indicator" },
    ["UIPageControl.pageIndicatorTintColor", RED],
    ["UIPageControl.currentPageIndicatorTintColor", BLUE],
  );
  assert.deepEqual(inkOf(dots), [
    ["item", "#ff0000ff"],
    ["chosen-item", "#0000ffff"],
  ]);
});

test("the days of a calendar take the colors for their own state", () => {
  const calendar = (type, ...inputs) => {
    const given = { initialDate: { year: 2024, month: 5, day: 14 } };
    return last(
      built(
        type,
        given,
        ...inputs.map(([name, ...rest]) => [`DatePickerThemeData.${name}`, ...rest]),
      ),
    );
  };
  assert.deepEqual(
    calendar(
      "CalendarDatePicker",
      ["dayForegroundColor", BLUE],
      ["dayForegroundColor", RED, "selected"],
    ),
    { day: "#0000ffff", "closed-day": "#0000ffff", "chosen-day": "#ff0000ff" },
  );
  // Today has colors of its own, also for its edge.
  const today = built("CalendarDatePicker", {}, ["DatePickerThemeData.todayForegroundColor", RED]);
  assert.ok(said(today).includes("today color #ff0000ff"));
  assert.ok(said(today).includes("today outlineColor #ff0000ff"));
  // Of a range only the two ends follow the theme.
  assert.deepEqual(calendar("DateRangePickerDialog", ["dayForegroundColor", BLUE]), {
    "chosen-day": "#0000ffff",
    "chosen-today": "#0000ffff",
  });
});

test("a state of a day that the table does not know is reported, and is none of the calendar", () => {
  const today = built("CalendarDatePicker", {}, [
    "DatePickerThemeData.todayForegroundColor",
    RED,
    "disabled",
  ]);
  assert.equal(today.control.parts, undefined);
  assert.match(JSON.stringify(today.unresolvedStyle), /has no place in the model/);
});

test("the clock tells the chosen number and the box that it sets from the others", () => {
  const clock = built(
    "TimePickerDialog",
    { initialTime: { hour: 10, minute: 8 } },
    ["TimePickerThemeData.dialTextColor", BLUE],
    ["TimePickerThemeData.dialTextColor", RED, "selected"],
    ["TimePickerThemeData.hourMinuteTextColor", BLUE],
  );
  assert.deepEqual(last(clock), {
    separator: "#0000ffff",
    "dial-number": "#0000ffff",
    "chosen-dial-number": "#ff0000ff",
    "time-field": "#0000ffff",
    "chosen-time-field": "#0000ffff",
  });
});

test("the color of a progress indicator is that of its line, and not of the track", () => {
  for (const type of ["LinearProgressIndicator", "CircularProgressIndicator"]) {
    const line = built(
      type,
      { value: 0.4 },
      [`${type}.color`, RED],
      [`${type}.backgroundColor`, BLUE],
    );
    assert.deepEqual(last(line), { "active-track": "#ff0000ff", track: "#0000ffff" });
    assert.equal(line.unresolvedStyle, undefined);
  }
});

test("a chip to choose is off without its callback", () => {
  const states = (type, onSelected) => built(type, { label: "A", onSelected }).control.state ?? [];
  assert.deepEqual(states("FilterChip", null), ["disabled"]);
  assert.deepEqual(states("ChoiceChip", null), ["disabled"]);
  assert.deepEqual(states("FilterChip", true), []);
});

const dp = (value) => ({ value, unit: "dp" });

test("what a table says of its rows reaches each row, by whether it holds the titles", () => {
  const cells = (type, name, words) => ({ type, arguments: { [name]: words } });
  const rowsOf = (...inputs) =>
    built(
      "DataTable",
      {
        columns: [cells("material.DataColumn", "label", "A")],
        rows: [
          cells("material.DataRow", "cells", [cells("material.DataCell", "child", "x")]),
          {
            type: "material.DataRow",
            arguments: { selected: true, cells: [cells("material.DataCell", "child", "y")] },
          },
        ],
      },
      ...inputs,
    );
  const said = (table) =>
    table.children.map(({ control }) =>
      Object.assign(
        {},
        ...(control.parts ?? []).flatMap(({ style }) =>
          style.map(({ property, value }) => ({ [property]: value.value })),
        ),
      ),
    );
  const table = rowsOf(
    ["DataTable.headingRowHeight", dp(40)],
    ["DataTable.dataRowColor", RED],
    ["DataTable.dataRowColor", BLUE, "selected"],
    ["DataTable.dividerThickness", dp(3)],
  );
  assert.deepEqual(said(table), [
    { height: 40 },
    { background: "#ff0000ff", borderBottomWidth: 3 },
    { background: "#0000ffff", borderBottomWidth: 3 },
  ]);
  assert.equal(table.unresolvedStyle, undefined);
  const wide = rowsOf(["DataTable.horizontalMargin", dp(30)]);
  assert.equal(wide.style, undefined);
  assert.deepEqual(said(wide)[1], { paddingStart: 30, paddingEnd: 30 });
});

test("a Compose control with a callback reports nothing, and one without takes no room for a finger", () => {
  const box = (type, given) =>
    controlTree({ platform: "compose", type, arguments: given, location }, convertElement);
  for (const [type, given] of [
    ["Checkbox", { checked: true, onCheckedChange: true }],
    ["RadioButton", { selected: true, onClick: true }],
    ["Slider", { value: 0.5, onValueChange: true }],
    ["TextField", { value: "Text", onValueChange: true }],
    ["FilterChip", { selected: true, label: "Chip", onClick: true }],
  ]) {
    const { unresolvedStyle, style } = box(type, given);
    assert.deepEqual([type, unresolvedStyle, style], [type, undefined, undefined]);
  }
  const [{ property, value }] = box("Switch", { checked: true, onCheckedChange: null }).style;
  assert.deepEqual([property, value.value], ["minInteractiveSize", 0]);
  // The look gives a box without that room less of its own.
  for (const [type, given] of [
    ["Checkbox", { checked: true, onCheckedChange: null }],
    ["TriStateCheckbox", { state: "On", onClick: null }],
    ["RadioButton", { selected: true, onClick: null }],
  ])
    assert.deepEqual([type, box(type, given).control.numbers], [type, { "shown-only": 1 }]);
});

test("a name without a part in the model is reported", () => {
  const button = built(
    "PopupMenuButton",
    {},
    ["PopupMenuButton.color", RED],
    ["PopupMenuButton.iconColor", BLUE],
  );
  assert.deepEqual(said(button), ["icon color #0000ffff"]);
  assert.deepEqual(
    button.unresolvedStyle.map(({ reason }) => reason),
    ["The background of menu of material.PopupMenuButton has no place in the model"],
  );
});

/** Classes that carry the style of another widget. */
const FOR = {
  Flutter: {
    ButtonBar: "button",
    ButtonBarThemeData: "button",
    ButtonStyle: "button",
    ButtonTheme: "button",
    CheckmarkableChipAttributes: "chip",
    ChipAttributes: "chip",
    CupertinoThumbPainter: "slider",
    DataCell: "table",
    DataColumn: "table",
    DatePickerThemeData: "date-picker",
    DeletableChipAttributes: "chip",
    DrawerController: "navigation-drawer",
    EditableText: "text-field",
    InputDecoration: "text-field",
    InputDecorationTheme: "text-field",
    InputDecorationThemeData: "text-field",
    ListWheelViewport: "picker-wheel",
    MenuThemeData: "menu",
    NavigationToolbar: "navigation-bar",
    PopupMenuThemeData: "menu-button",
    ExpansionPanel: "panel",
    ProgressIndicatorThemeData: "progress-bar",
    RawMaterialButton: "button",
    RenderEditable: "text-field",
    RenderListWheelViewport: "picker-wheel",
    RenderParagraph: "text-label",
    RichText: "text-label",
    RoundRangeSliderThumbShape: "range-slider",
    RoundRangeSliderTickMarkShape: "range-slider",
    RoundSliderOverlayShape: "slider",
    RoundSliderThumbShape: "slider",
    RoundSliderTickMarkShape: "slider",
    ScrollbarPainter: "scrollbar",
    SearchAnchor: "search-view",
    SearchViewThemeData: "search-view",
    SelectableChipAttributes: "chip",
    SubmenuButton: "menu-item",
    TextSelectionThemeData: "text-field",
    TimePickerThemeData: "time-picker",
    ToggleablePainter: "checkbox",
    UnderlineTabIndicator: "tab-strip",
    UserAccountsDrawerHeader: "navigation-drawer-header",
  },
  Compose: {
    Above: "text-field",
    AppBarWithSearchColors: "navigation-bar",
    Attached: "text-field",
    CheckboxColors: "checkbox",
    ChipColors: "chip",
    Cutout: "text-field",
    DatePickerColors: "date-picker",
    DialogProperties: "dialog",
    FloatingToolbarColors: "toolbar",
    Inside: "text-field",
    ListItemColors: "list-row",
    MenuItemColors: "menu-item",
    NavigationBarItemColors: "tab-bar-item",
    NavigationDrawerItemColors: "navigation-drawer-item",
    NavigationItemColors: "tab-bar-item",
    NavigationRailItemColors: "navigation-rail-item",
    PopupProperties: "menu",
    RadioButtonColors: "radio-button",
    RichTooltipColors: "tooltip",
    ScaffoldKt: "page",
    SearchBarColors: "search-field",
    SelectableChipColors: "chip",
    SelectableMenuItemColors: "menu-item",
    SliderColors: "slider",
    SwitchColors: "switch",
    TextFieldColors: "text-field",
    TimeInputColors: "time-input",
    TimePickerColors: "time-picker",
    TimePickerShapes: "time-picker",
    TopAppBarColors: "navigation-bar",
    WideNavigationRailColors: "navigation-rail",
    iconColor: "floating-action-button",
    iconSize: "floating-action-button",
    material3: "progress-bar",
  },
  iOS: {
    CheckmarkOptions: "list-row",
    Configuration: "button",
    CustomViewConfiguration: "list-row",
    DeleteOptions: "list-row",
    DetailOptions: "list-row",
    DisclosureIndicatorOptions: "list-row",
    InsertOptions: "list-row",
    LabelOptions: "list-row",
    MultiselectOptions: "list-row",
    OutlineDisclosureOptions: "list-row",
    PopUpMenuOptions: "list-row",
    ReorderOptions: "list-row",
    Sidebar: "page",
    UIBarAppearance: "navigation-bar",
    UIBarButtonItemStateAppearance: "navigation-bar",
    UIBarItem: "toolbar-button",
    UIContentUnavailableConfiguration: "empty-state",
    UIListContentConfiguration: "list-row",
    UIListSeparatorConfiguration: "list-row",
    UINavigationBarAppearance: "navigation-bar",
    UINavigationItem: "navigation-bar",
    UITabBarAppearance: "tab-bar",
    UITabBarItemStateAppearance: "tab-bar",
    UITabSidebarItem: "page",
    UITableViewRowAction: "swipe-action",
    UIToolbarAppearance: "toolbar",
  },
  macOS: {},
  GTK: {
    AboutDialog: "about-dialog",
    Calendar: "calendar",
    DropDown: "drop-down-list",
    Entry: "text-field",
    FileChooserWidget: "file-picker",
    FontChooser: "font-picker",
    FontDialogButton: "font-button",
    Frame: "group-box",
    HeaderBar: "title-bar",
    InfoBar: "message-bar",
    Notebook: "page",
    NotebookPage: "page",
    PasswordEntry: "password-field",
    Popover: "popover",
    ProgressBar: "progress-bar",
    Range: "slider",
    Scale: "slider",
    SearchBar: "search-field",
    TextView: "text-area",
    TreeExpander: "tree-expander",
    TreeView: "tree",
    TreeViewColumn: "tree",
    Window: "window",
  },
};

/** Classes with a part that is not one of a control: routes, the colors of a whole app and the bars
 * of the device. */
const NO_CONTROL = {
  Flutter: [
    "BoxDecoration",
    "CupertinoModalPopupRoute",
    "CupertinoRouteTransitionMixin",
    "CupertinoTextThemeData",
    "DefaultSelectionStyle",
    "FadeInImage",
    "GlowingOverscrollIndicator",
    "InkResponse",
    "InteractiveInkFeature",
    "MaterialRouteTransitionMixin",
    "MediaQueryData",
    "ModalRoute",
    "PageRouteBuilder",
    "RawDialogRoute",
    "SpellCheckConfiguration",
    "SystemUiOverlayStyle",
    "TextTheme",
    "ThemeData",
    "TreeSliverNode",
  ],
  Compose: [
    "AutofillHighlightKt",
    "Bullet",
    "InsetRing",
    "InteractiveScrollbar",
    "InteractiveScrollbarColors",
    "NonInteractiveScrollbar",
    "RippleAlpha",
    "RippleConfiguration",
    "TextSelectionColors",
    "TextStyle",
  ],
  iOS: [
    "CALayer",
    "CustomizableToolbarContent",
    "Detent",
    "EnvironmentValues",
    "LaunchOptions",
    "NSTextLayoutManager",
    "NSTextListElement",
    "PinnedScrollableViews",
    "Scene",
    "ToolbarContent",
    "UIApplication",
    "UIBackgroundConfiguration",
    "UICollectionLayoutListConfiguration",
    "UICollectionViewCell",
    "UICollectionViewFlowLayout",
    "UIPresentationController",
    "UIStatusBarManager",
    "UITextInput",
    "UIViewController",
    "View",
  ],
  macOS: [
    "NSCollectionViewFlowLayout",
    "NSMenuToolbarItem",
    "NSScrollView",
    "NSText",
    "NSTextInsertionIndicator",
  ],
  GTK: ["CellRendererText", "Gtk", "Paned", "TextTag"],
};

/** Every input of a toolkit that speaks of a part of a widget, as `[path, name of the part]`. */
function partInputs(platform) {
  const own = new Map(read("input/native.v1.json").entries.map(({ input, on }) => [input, on]));
  const nameOf = (path, depth = 0) => {
    const alias = nativeAliases.get(path) ?? nativeBundles.get(path);
    if (!alias) return own.get(path);
    const next = alias.as && depth < 6 ? nameOf(alias.as, depth + 1) : undefined;
    return alias.part ?? ([alias.on, next].filter(Boolean).join("/") || undefined);
  };
  const paths = new Set([...own.keys(), ...nativeAliases.keys(), ...nativeBundles.keys()]);
  const inputs = [...paths]
    .filter((path) => path.startsWith(`${platform}/`))
    .map((path) => [path.slice(platform.length + 1), nameOf(path)]);
  // `child`, `item` and `row-2` are widgets of their own, and `ElevatedButton` is a whole one.
  return inputs.filter(
    ([, on]) => on && !/^[A-Z]|^(page|child|item|cell|sliver|row)(-\d+)?$/.test(on),
  );
}

for (const [platform, owners] of Object.entries(FOR))
  test(`every name of a part in ${platform} is mapped to a part of the model, or listed as open`, () => {
    const missing = new Set();
    const homeless = new Set();
    const name = platform.toLowerCase();
    for (const [path, on] of partInputs(platform)) {
      const [type] = path.split("(")[0].split(/\.(?=[^.]*$)/);
      const base = type.split(".").at(-1);
      const kind =
        owners[base] ??
        bindingFor(name, type)?.kind ??
        bindingFor(name, type.replace(/Theme(Data)?$|Style$/, ""))?.kind;
      if (!kind) {
        homeless.add(base);
        continue;
      }
      const {
        names = {},
        inputs = {},
        sizes = {},
        open = [],
      } = table.platforms[name].kinds[kind] ?? {};
      const short = path.split(".").slice(-2).join(".");
      if (!names[on] && !inputs[short] && !sizes[short] && !open.includes(on))
        missing.add(`${kind} ${on} ${base}`);
    }
    assert.deepEqual([...missing].sort(), []);
    assert.deepEqual([...homeless].sort(), NO_CONTROL[platform]);
  });

test("a stepper gives its lines and circles to its steps, by whether each is active", () => {
  const step = (title, isActive) => ({ type: "material.Step", arguments: { title, isActive } });
  const stepper = built(
    "Stepper",
    { currentStep: 0, steps: [step("A", true), step("B", false)] },
    ["Stepper.connectorColor", BLUE],
    ["Stepper.connectorColor", RED, "selected"],
    ["Stepper.connectorThickness", 3],
  );
  assert.equal(stepper.control.numbers["connector-width"], 3);
  const [first, second] = stepper.children;
  assert.deepEqual(last(first), {
    connector: "#0000ffff",
    "chosen-connector": "#ff0000ff",
    icon: "#ff0000ff",
  });
  assert.deepEqual(last(second), {
    connector: "#0000ffff",
    "chosen-connector": "#ff0000ff",
    icon: "#0000ffff",
  });
});

test("the dot at the end of a progress bar has a color and a radius of its own", () => {
  const { control } = built(
    "LinearProgressIndicator",
    { value: 0.4, year2023: false },
    ["LinearProgressIndicator.color", BLUE],
    ["LinearProgressIndicator.stopIndicatorColor", RED],
    ["LinearProgressIndicator.stopIndicatorRadius", 1],
  );
  assert.deepEqual(last({ control }), { "active-track": "#0000ffff", "end-mark": "#ff0000ff" });
  assert.equal(control.numbers["stop-radius"], 1);
});

/** What the attributes of an Android view say of its parts, and the names that stay open. */
const android = (kind, ...inputs) => {
  const facts = inputs.map(([name, value]) => ({
    platform: "Android",
    path: `R.attr.${name}`,
    value,
    from,
  }));
  const { parts, open } = controlParts({ platform: "android", kind, facts }, convertElement);
  return { parts: said({ control: { parts } }), open: open.map(({ on }) => on) };
};

test("the pickers of Android take the attributes that their views read", () => {
  // Of the text style of the header a view takes the color alone, fainter for what is not chosen.
  const text = { textColor: { value: RED }, textSize: { value: 30, unit: "sp" } };
  assert.deepEqual(android("date-picker", ["headerMonthTextAppearance", text]), {
    parts: ["headline color #ff0000ff", "overline color #ff000042"],
    open: [],
  });
  assert.deepEqual(
    android(
      "time-picker",
      ["numbersTextColor", RED],
      ["numbersSelectorColor", BLUE],
      ["numbersBackgroundColor", BLUE],
    ),
    {
      parts: [
        "dial-number color #ff0000ff",
        "chosen-dial-number color #ff0000ff",
        "hand background #0000ffff",
        "dial background #0000ffff",
      ],
      open: [],
    },
  );
  assert.deepEqual(android("clock", ["hand_hourTint", RED], ["hand_minuteTintMode", "multiply"]), {
    parts: ["hour-hand color #ff0000ff"],
    open: ["minuteHand"],
  });
});

test("the insets of a toolbar are numbers of the bar, and none of its style", () => {
  const facts = [
    ["contentInsetStart", { value: 40, unit: "dp" }],
    ["titleTextColor", RED],
  ].map(([name, value]) => ({ platform: "Android", path: `R.attr.${name}`, value, from }));
  const split = splitFacts({ platform: "android", kind: "navigation-bar" }, facts);
  assert.deepEqual(split.numbers, { "inset-start": 40 });
  assert.deepEqual(split.facts, facts.slice(1));
});

test("an attribute that a view of Android no longer reads changes nothing and is not open", () => {
  assert.deepEqual(android("calendar", ["weekNumberColor", RED], ["focusedMonthDateColor", RED]), {
    parts: [],
    open: [],
  });
  assert.deepEqual(android("time-picker", ["amPmTextColor", RED]), { parts: [], open: [] });
});

test("the tables of the toolkits use the names of the model", () => {
  for (const [platform, { kinds }] of Object.entries(table.platforms))
    for (const [kind, { items, names = {}, inputs = {} }] of Object.entries(kinds)) {
      const targets = [...Object.values(names), ...Object.values(inputs)]
        .flat()
        .flatMap((one) => (typeof one === "string" ? one : (one.to ?? [])));
      for (const target of targets) {
        const part = /^[a-z-]+/.exec(target)[0];
        assert.ok(shared.parts[part], `${platform} ${kind}: ${part}`);
        const isOfItem = items?.parts.includes(part);
        assert.ok(shared.kinds[isOfItem ? items.kind : kind]?.[part], `${kind} has no ${part}`);
      }
      for (const part of items?.parts ?? [])
        assert.ok(shared.kinds[items.kind][part], `${items.kind} has no ${part}`);
    }
});
