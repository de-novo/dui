// Writes rules/controls/uikit.v1.json, the look of UIKit and SwiftUI controls on iOS 26, from
// what the UIKit reference host recorded in the runtime of an iPhone
// (rules/controls/measured/uikit-phone.v1.json) and, for what that runtime does not draw, under Mac
// Catalyst with the iPad idiom (uikit.v1.json). A size, inset, font or system color comes from
// UIKit's own answer; a fill, corner or mark that UIKit does not answer comes from the host's
// picture and is cited as `measured`. A value that Apple documents differently for an iPhone,
// or that only a Mac window has, is cited as `catalyst`. Every kind the host has not measured
// comes from the `cupertino` look, which the table extends; the expanded control names each.
//
//   node scripts/platforms/uikit-look.mjs            compare with the recorded table
//   node scripts/platforms/uikit-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { controlRegistry, Facts, shadesOfTint } from "../../target/look-tools/look-facts.cjs";
import { labelHeights, lineOf, typeset } from "./label-lines.mjs";
import { withInactive } from "./appkit-look/shared.mjs";
import { backButton, navigationBar, sharedGlass, toolbar, toolbarButton } from "./uikit-look/bars.mjs";
import { button, buttonToggle } from "./uikit-look/buttons.mjs";
import { findBar } from "./uikit-look/find.mjs";
import { controlGroup, iconLabel, labeledValue, menuPicker } from "./uikit-look/layout.mjs";
import { listRow } from "./uikit-look/list.mjs";
import { colorButton } from "./uikit-look/color-well.mjs";
import { loadingRing, scrollIndicator, textCursor } from "./uikit-look/live.mjs";
import { gauge } from "./uikit-look/meters.mjs";
import { expander } from "./uikit-look/outline.mjs";
import { pageDot, pageIndicator } from "./uikit-look/page-dots.mjs";
import { plainButton } from "./uikit-look/plain-buttons.mjs";
import { progressRing } from "./uikit-look/ring.mjs";
import { search, token } from "./uikit-look/search.mjs";
import { listSection } from "./uikit-look/sections.mjs";
import { segment, segmentedControl } from "./uikit-look/segments.mjs";
import { slider } from "./uikit-look/sliders.mjs";
import { rowCheck, rowHandle } from "./uikit-look/row-marks.mjs";
import { splitView } from "./uikit-look/split.mjs";
import { stepper } from "./uikit-look/steppers.mjs";
import { tabSidebar, tabSidebarItem } from "./uikit-look/sidebar.mjs";
import { tabBar, tabBarItem } from "./uikit-look/tabs.mjs";
import { table as tableControl, tableRow } from "./uikit-look/table.mjs";
import { list, sectionHeader } from "./uikit-look/tables.mjs";
import { progress, toggle } from "./uikit-look/values.mjs";
import { onGround } from "./uikit-look/bar-ground.mjs";
import { withItemStyles } from "./uikit-look/tab-item-styles.mjs";
import { PANELS } from "./uikit-look/panels.mjs";
import { withTopTabs } from "./uikit-look/top-tabs.mjs";
import { wideColumns } from "./uikit-look/columns.mjs";
import { phoneBars, phoneGlass } from "./uikit-look/phone-bars.mjs";
import { SHAPED_BY_PHONE, onPhone } from "./uikit-look/phone.mjs";

const bindings = {
  backButton,
  button,
  controlGroup,
  token,
  colorButton,
  menuPicker,
  expander,
  findBar,
  gauge,
  iconLabel,
  labeledValue,
  list,
  listRow,
  listSection,
  sectionHeader,
  navigationBar,
  pageDot,
  pageIndicator,
  plainButton,
  progress,
  progressRing,
  loadingRing,
  rowCheck,
  rowHandle,
  scrollIndicator,
  search,
  segment,
  segmentedControl,
  slider,
  splitView,
  stepper,
  toggle,
  tabBar,
  tabBarItem,
  tabSidebar,
  tabSidebarItem,
  table: tableControl,
  tableRow,
  textCursor,
  toolbar,
  buttonToggle,
  toolbarButton,
};

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
/// The measured files: the UIKit host under Mac Catalyst and in the runtime of an iPhone, the panels
/// that iOS itself lays out, from pictures of a simulated iPhone, and how the colors change in an app
/// with a tint of its own (uikit-tints.mjs).
const MEASURED = { mac: "uikit", phone: "uikit-phone", panels: "ios-panels", pad: "ipad-panels", tints: "uikit-tints" };
const OUTPUT = path("rules/controls/uikit.v1.json");
const DOCS = "https://developer.apple.com/documentation/";

export const SOURCES = {
  measured:
    "rules/controls/measured/uikit-phone.v1.json (scripts/platforms/uikit-host in the runtime of an iPhone) and, for the cases of scripts/platforms/uikit-look/phone.mjs, uikit.v1.json (Mac Catalyst with the iPad idiom)",
  catalyst:
    "rules/controls/measured/uikit.v1.json: what Mac Catalyst draws where an iPhone has no such state or Apple documents another value; docs/en/platform-inventory.md lists each",
  colors: "https://developer.apple.com/design/human-interface-guidelines/color",
  elementColors: `${DOCS}uikit/ui-element-colors`,
  button: `${DOCS}uikit/uibutton/configuration`,
  plainButton: `${DOCS}uikit/uibutton/buttontype`,
  toggleButton: `${DOCS}swiftui/togglestyle/button`,
  switch: `${DOCS}uikit/uiswitch`,
  slider: `${DOCS}uikit/uislider`,
  progress: `${DOCS}uikit/uiprogressview`,
  ring: `${DOCS}uikit/uiactivityindicatorview`,
  field: `${DOCS}uikit/uitextfield`,
  secretField: `${DOCS}uikit/uitextinputtraits/issecuretextentry`,
  swiftLink: `${DOCS}swiftui/link`,
  divider: `${DOCS}swiftui/divider`,
  textCursor: `${DOCS}uikit/uistandardtextcursorview`,
  scrollView: `${DOCS}uikit/uiscrollview`,
  refresh: `${DOCS}uikit/uirefreshcontrol`,
  textView: `${DOCS}uikit/uitextview`,
  selection: "docs/en/platform-inventory.md, the selected text of a field, measured on an iPhone 17 Pro with iOS 26.5",
  search: `${DOCS}uikit/uisearchtextfield`,
  find: `${DOCS}uikit/uifindinteraction`,
  segmented: `${DOCS}uikit/uisegmentedcontrol`,
  stepper: `${DOCS}uikit/uistepper`,
  outline: `${DOCS}swiftui/disclosuregroup`,
  labeled: `${DOCS}swiftui/labeledcontent`,
  iconLabel: `${DOCS}swiftui/label`,
  picker: `${DOCS}swiftui/picker`,
  group: `${DOCS}swiftui/controlgroup`,
  split: `${DOCS}uikit/uisplitviewcontroller`,
  alert: `${DOCS}uikit/uialertcontroller`,
  label: `${DOCS}uikit/uilabel`,
  editMenu: `${DOCS}uikit/uieditmenuinteraction`,
  menu: `${DOCS}uikit/uimenu`,
  paste: `${DOCS}uikit/uipastecontrol`,
  popover: `${DOCS}uikit/uipopoverpresentationcontroller`,
  sheet: `${DOCS}uikit/uisheetpresentationcontroller`,
  colorWell: `${DOCS}uikit/uicolorwell`,
  gauge: `${DOCS}swiftui/gauge`,
  groupBox: `${DOCS}swiftui/groupbox`,
  pageControl: `${DOCS}uikit/uipagecontrol`,
  calendar: `${DOCS}uikit/uicalendarview`,
  datePicker: `${DOCS}uikit/uidatepicker`,
  empty: `${DOCS}uikit/uicontentunavailableview`,
  listCell: `${DOCS}uikit/uilistcontentconfiguration`,
  section: `${DOCS}swiftui/section`,
  tableView: `${DOCS}uikit/uitableview`,
  tableHeader: `${DOCS}uikit/uitableviewheaderfooterview`,
  navigation: `${DOCS}uikit/uinavigationbar`,
  tabs: `${DOCS}uikit/uitabbar`,
  table: `${DOCS}swiftui/table`,
  colorSheet: `${DOCS}uikit/uicolorpickerviewcontroller`,
  fontSheet: `${DOCS}uikit/uifontpickerviewcontroller`,
  dictionarySheet: `${DOCS}uikit/uireferencelibraryviewcontroller`,
  shareSheet: `${DOCS}uikit/uiactivityviewcontroller`,
  formats: `${DOCS}uikit/uitextformattingviewcontroller`,
  filePanel: `${DOCS}uikit/uidocumentpickerviewcontroller`,
  launchScreen: `${DOCS}swiftui/documentlaunchview`,
  // Preserve the recorded source label across the Rust migration.
  drawn: "scripts/platforms/shapes.mjs: plain geometry at the box, vertices and stroke the host measured; no symbol is copied",
};

/// The system colors the table names, by token, with the UIColor each one is. The HIG
/// documents the values of the standard colors for iOS 26; the element colors have no
/// published values.
const SYSTEM_COLORS = {
  tint: ["tintColor", "elementColors"],
  label: ["label", "elementColors"],
  secondaryLabel: ["secondaryLabel", "elementColors"],
  tertiaryLabel: ["tertiaryLabel", "elementColors"],
  placeholderText: ["placeholderText", "elementColors"],
  systemFill: ["systemFill", "elementColors"],
  secondarySystemFill: ["secondarySystemFill", "elementColors"],
  tertiarySystemFill: ["tertiarySystemFill", "elementColors"],
  quaternarySystemFill: ["quaternarySystemFill", "elementColors"],
  separator: ["separator", "elementColors"],
  systemBackground: ["systemBackground", "elementColors"],
  secondarySystemBackground: ["secondarySystemBackground", "elementColors"],
  systemBlue: ["systemBlue", "colors"],
  systemGray: ["systemGray", "colors"],
};
/// The style property with which an app replaces a color on one control.
const AUTHOR = { tint: "accentColor", tintInactive: "accentColor", steadyTint: "accentColor" };

/// The values the HIG documents for iOS 26 (Color, "System colors"). A measured value that
/// differs is what Mac Catalyst draws.
const DOCUMENTED = {
  systemBlue: { light: "#0088ff", dark: "#0091ff" },
  systemGray: { light: "#8e8e93", dark: "#8e8e93" },
};

function systemColors(measured) {
  const colors = {};
  for (const [token, [name, source]] of Object.entries(SYSTEM_COLORS)) {
    const { light, dark } = measured.colors[name];
    const documented = DOCUMENTED[token];
    const differs = documented && (documented.light !== light || documented.dark !== dark);
    colors[token] = { light, dark, source: differs ? "catalyst" : source, ...(AUTHOR[token] ? { author: AUTHOR[token] } : {}) };
  }
  return colors;
}

/// UIKit covers a pixel by the share of it that lies inside a shape. These kinds stand on whole
/// pixels: a table view, a bar, a search field and SwiftUI place their parts there.
const WHOLE_PIXELS = ["chip", "list", "list-row", "navigation-bar", "search-field", "slider", "toolbar-button"];

/// An iPhone keeps the fractions of a font's ascent and puts each baseline on the next device pixel; Mac
/// Catalyst has whole points.
const IPHONE_TEXT = { glyphSmoothing: "grayscale", fontMetricsRounding: "none", glyphPlacement: "row-under" };

/// The facts of the panels, which share the colors and the shapes of the table. An iPhone has no
/// inactive window.
function panelFacts(facts, measured) {
  // The window of the table is not behind a panel, so only an opaque color of the system can be
  // told from a picture.
  const opaque = Object.entries(facts.system.tokens).filter(([, color]) => [color.light, color.dark].every((value) => value.length === "#rrggbb".length));
  const panels = new Facts(measured, { ...facts.system, tokens: Object.fromEntries(opaque) });
  Object.assign(panels, { tokens: facts.tokens, glyphs: facts.glyphs, inactive: facts.inactive });
  panels.color = (token, id, name, field, under) => Facts.prototype.color.call(panels, token, id, name, field, under, { inactive: false });
  return panels;
}

/// The measured files as `table` takes them.
export const measuredFiles = () => Object.fromEntries(Object.entries(MEASURED).map(([name, file]) => [name, JSON.parse(readFileSync(path(`rules/controls/measured/${file}.v1.json`), "utf8"))]));

/// The table; without `tints`, every color as the pictures show it. Without `phone` it is the look
/// of UIKit under Mac Catalyst, without the kinds that only an iPhone shapes.
export function table({ mac, phone, panels: measuredPanels, pad, tints }) {
  const measured = phone ? onPhone(mac, phone, measuredPanels) : mac;
  const colors = systemColors(measured);
  const facts = new Facts(measured, { tokens: colors, window: colors.systemBackground });
  // Mac Catalyst drew its pictures with its own ink, also where the look has the colors of an iPhone.
  facts.inkOfMac = (measured.colorsOfMac ?? measured.colors).label.light;
  const controls = {};
  for (const [kind, build] of controlRegistry(bindings)) if (phone || !SHAPED_BY_PHONE.includes(kind)) controls[kind] = build(facts);
  const panels = panelFacts(facts, measuredPanels);
  for (const [kind, build] of Object.entries(PANELS)) controls[kind] = build(panels);
  if (phone) Object.assign(controls, phoneBars(panels, controls), { "split-view": wideColumns(panelFacts(facts, pad), sharedGlass(facts), controls["split-view"]) });
  if (phone) phoneGlass(panels);
  controls["navigation-bar"] = onGround(panels, controls["navigation-bar"]);
  Object.assign(controls, withItemStyles(panels, controls["tab-bar"], controls["tab-bar-item"]));
  if (phone) Object.assign(controls, withTopTabs(panelFacts(facts, pad), controls["tab-bar"], controls["tab-bar-item"]));
  const { spacing } = measured.system;
  const heights = labelHeights(measured.cases);
  // UIKit sets the letters wider than the default of the system font below 20 points.
  const type = (size) => ({ letterSpacing: spacing[size] ?? 0, ...lineOf(size, heights) });
  for (const look of Object.values(controls)) look.root = typeset(withInactive(look.root, facts.inactive), type);
  for (const kind of WHOLE_PIXELS) controls[kind].root.style = { ...controls[kind].root.style, pixelSnapping: "auto" };
  // Only a Mac window is ever inactive.
  for (const [token, entry] of Object.entries(facts.tokens)) {
    colors[token] = { ...entry, source: token.endsWith("Inactive") ? "catalyst" : entry.source };
  }
  if (tints) shadesOfTint(colors, tints.cases, { bases: ["tint", "tintInactive"], window: "systemBackground" });
  return {
    schemaVersion: 1,
    look: "uikit",
    system: "iOS 26",
    extends: "cupertino",
    base: { fontFamily: "system-ui", fontOpticalSize: "auto", fontTracking: "auto", fontSize: 17, fontWeight: 400, pixelSnapping: "none", ...type(17), textWidthRounding: "device-pixel", ...(phone ? IPHONE_TEXT : {}) },
    sources: SOURCES,
    colors: Object.fromEntries(Object.entries(colors).sort(([a], [b]) => a.localeCompare(b))),
    glyphs: facts.glyphs,
    controls,
  };
}

/// The same look with the values of Mac Catalyst, with which a picture of Catalyst is compared: it
/// proves how the look is built, and the iPhone's pictures prove the values of the table.
export function tableOfMac({ mac, panels, tints } = measuredFiles()) {
  return table({ mac, panels, tints });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const text = `${JSON.stringify(table(measuredFiles()), null, 2)}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/uikit.v1.json");
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(same ? "uikit look: same as generated" : "uikit look: differs from the measured file");
    process.exitCode = same ? 0 : 1;
  }
}
