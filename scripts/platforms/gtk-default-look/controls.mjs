// One builder per kind of control the GTK host drew in GTK's own theme. Each reads the measured
// cases and returns the entry of rules/controls/gtk.v1.json. A builder of ../gtk-look stands
// here where only the colors differ, which it checks against the pictures of this theme.
import { alertDialog, menuBarItem } from "../gtk-look/overlays.mjs";
import { statusBar } from "../gtk-look/panes.mjs";
import { GLYPHS as PLAIN } from "../gtk-look/glyphs.mjs";
import { button, colorButton, dialogAction, dropDown, link, menuButton, volumeButton } from "./buttons.mjs";
import { checkbox, radio, segment, segments, toggle } from "./choices.mjs";
import { numberField, passwordField, searchField, textArea, textField } from "./fields.mjs";
import { list, listRow, table, tableRow, tree, treeItem } from "./lists.mjs";
import { menu, menuBar, menuItem, menuSeparator, popover } from "./overlays.mjs";
import { divider, expander, groupBox, image, label, messageBar, page, sidebar, sidebarItem, tab, tabStrip, titleBar, toolbar, windowControls } from "./panes.mjs";
import { calendar, palette } from "./pickers.mjs";
import { gauge, progress, scrollbar, slider, spinner } from "./ranges.mjs";

export const CONTROLS = {
  "alert-dialog": alertDialog,
  button: (facts) => button(facts),
  calendar,
  checkbox,
  "color-button": colorButton,
  "color-picker": palette,
  "dialog-action": dialogAction,
  divider,
  "drop-down-list": dropDown,
  expander,
  gauge,
  "group-box": groupBox,
  icon: image,
  "icon-button": (facts) => button(facts),
  link,
  list,
  "list-row": listRow,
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
  "password-field": passwordField,
  popover,
  "progress-bar": progress,
  "progress-ring": spinner,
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
  table,
  "table-row": tableRow,
  "text-area": textArea,
  "text-field": textField,
  "text-label": label,
  "title-bar": titleBar,
  "toggle-button": (facts) => button(facts),
  toolbar,
  tree,
  "tree-item": treeItem,
  "volume-button": volumeButton,
  "window-controls": windowControls,
};

/// The marks of ../gtk-look but for those in a check button, which this theme draws in a box of
/// 16 points: a wide check and a dash with round ends, as plain geometry.
export const GLYPHS = {
  ...PLAIN,
  check: { viewBox: "0 0 16 16", d: "M3.7 7.1L7.2 10.5L13.9 4.7", source: "drawn", stroke: 3 },
  chosen: PLAIN.check,
  dash: { viewBox: "0 0 16 16", d: "M4 6H10A2 2 0 0 1 10 10H4A2 2 0 0 1 4 6Z", source: "drawn" },
};
