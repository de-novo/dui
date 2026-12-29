// One builder per kind of control the GTK host drew. Each reads the measured cases and returns
// the entry of rules/controls/adwaita.v1.json.
import {
  aboutCredit, aboutDialog,
  gtkTitleBar, gtkToolbar, gtkWindowControls, gtkWindowParts,
  gtkCalendar, gtkChooser,
  gtkList, gtkListRow, gtkTree, gtkTreeItem, gtkTable, gtkTableRow,
  grid, gridCell, sectionTitle, treeExpander,
  gtkFontPicker as fontPicker,
  shortcutLabel, shortcutsColumn, shortcutsGroup, shortcutsRow, shortcutsSection, shortcutsWindow,
  gtkAppPicker, gtkAppRow, gtkWithLock as withLock, gtkWindow as appWindow, gtkTooltip as tooltip,
} from "../../../target/look-tools/look-facts.cjs";
import { button, colorButton, dropDown, link, menuButton, volumeButton } from "./buttons.mjs";
import { checkbox, radio, segment, segments, toggle } from "./choices.mjs";
import { numberField, passwordField, searchField, textArea, textField } from "./fields.mjs";
import { alertDialog, dialogAction, menu, menuBar, menuBarItem, menuItem, menuSeparator, popover } from "./overlays.mjs";
import { divider, expander, groupBox, image, label, messageBar, page, paneDivider, sidebar, sidebarItem, statusBar, tab, tabStrip } from "./panes.mjs";
import { gauge, progress, ring, scrollbar, slider } from "./ranges.mjs";

const LINK = "$linkInText";
export const CONTROLS = {
  tooltip: (facts) => tooltip(facts, "#000006cc"),
  window: (facts) => appWindow(facts, gtkWindowParts(facts, false)),
  "about-credit": (facts) => aboutCredit(facts, LINK),
  "about-dialog": (facts) => aboutDialog(facts, { ...gtkWindowParts(facts, false), edge: "$border over $window", ink: "$text", link: LINK }),
  "app-picker": (facts) => gtkAppPicker(facts, false),
  "app-row": (facts) => gtkAppRow(facts, false),
  "alert-dialog": alertDialog,
  button: (facts) => withLock(facts, button(facts)),
  calendar: (facts) => gtkCalendar(facts, false),
  checkbox,
  "color-button": colorButton,
  "color-picker": (facts) => gtkChooser(facts, false),
  "dialog-action": dialogAction,
  divider,
  "drop-down-list": dropDown,
  expander,
  "font-picker": (facts) => fontPicker(facts, false, button(facts, "icon-button").root),
  gauge,
  "grid-cell": (facts) => gridCell(facts, false),
  "grid-list": (facts) => grid(facts, false),
  "group-box": groupBox,
  icon: image,
  "icon-button": (facts) => button(facts),
  "keyboard-shortcut-label": (facts) => shortcutLabel(facts, false),
  "keyboard-shortcuts-column": shortcutsColumn,
  "keyboard-shortcuts-group": shortcutsGroup,
  "keyboard-shortcuts-row": (facts) => shortcutsRow(facts, false),
  "keyboard-shortcuts-section": shortcutsSection,
  "keyboard-shortcuts-window": (facts) => shortcutsWindow(facts, facts.node("keyboard-shortcuts-window-height-6", "button", 3).width),
  link,
  list: (facts) => gtkList(facts, false),
  "list-row": (facts) => gtkListRow(facts, false),
  "list-section-header": (facts) => sectionTitle(facts),
  menu,
  "menu-bar": menuBar,
  "menu-bar-item": menuBarItem,
  "menu-button": menuButton,
  "menu-item": menuItem,
  "menu-separator": menuSeparator,
  "message-bar": messageBar,
  "navigation-sidebar": sidebar,
  "navigation-sidebar-item": sidebarItem,
  "number-field": numberField,
  page,
  "pane-divider": (facts) => paneDivider(facts),
  "password-field": passwordField,
  popover,
  "progress-bar": progress,
  "progress-ring": ring,
  "radio-button": radio,
  scrollbar,
  "search-field": searchField,
  segment,
  "segmented-control": segments,
  slider,
  "status-bar": statusBar,
  switch: toggle,
  tab,
  "tab-strip": tabStrip,
  table: (facts) => gtkTable(facts, false),
  "table-row": (facts) => gtkTableRow(facts, false),
  "text-area": textArea,
  "text-field": textField,
  "text-label": label,
  "title-bar": (facts) => gtkTitleBar(facts, false),
  "toggle-button": (facts) => button(facts),
  toolbar: (facts) => gtkToolbar(facts, false),
  tree: (facts) => gtkTree(facts, false),
  "tree-expander": (facts) => treeExpander(facts),
  "tree-item": (facts) => gtkTreeItem(facts, false),
  "volume-button": volumeButton,
  "window-controls": (facts) => gtkWindowControls(facts, false),
};

const wide = (entry) => ({ ...entry, root: { ...entry.root, style: { ...entry.root.style, width: "fill" } } });

/// Kinds the host does not draw that are one it does draw under another name.
export const ALIKE = {
  dialog: ["alert-dialog", (entry) => entry],
  "font-button": ["icon-button", (entry) => ({ ...entry, root: { ...entry.root, parts: [{ name: "label", style: { whiteSpace: "nowrap" }, slot: "label", text: "None" }, { name: "size", slot: "size", text: "10" }] } })],
  "wide-button": ["icon-button", wide],
};
