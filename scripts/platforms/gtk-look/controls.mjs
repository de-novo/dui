// One builder per kind of control the GTK host drew. Each reads the measured cases and returns
// the entry of rules/controls/adwaita.v1.json.
import { button, colorButton, dropDown, link, menuButton, volumeButton } from "./buttons.mjs";
import { checkbox, radio, segment, segments, toggle } from "./choices.mjs";
import { numberField, passwordField, searchField, textArea, textField } from "./fields.mjs";
import { list, listRow, table, tableRow, treeItem } from "./lists.mjs";
import { alertDialog, dialogAction, menu, menuBar, menuBarItem, menuItem, menuSeparator, popover } from "./overlays.mjs";
import { divider, expander, groupBox, image, label, messageBar, page, sidebar, sidebarItem, statusBar, tab, tabStrip, titleBar, toolbar, windowControls } from "./panes.mjs";
import { calendar, palette } from "./pickers.mjs";
import { gauge, progress, ring, scrollbar, slider } from "./ranges.mjs";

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
  table: (facts) => table(facts),
  "table-row": tableRow,
  "text-area": textArea,
  "text-field": textField,
  "text-label": label,
  "title-bar": titleBar,
  "toggle-button": (facts) => button(facts),
  toolbar,
  tree: (facts) => table(facts, "tree"),
  "tree-item": treeItem,
  "volume-button": volumeButton,
  "window-controls": windowControls,
};

const wide = (entry) => ({ ...entry, root: { ...entry.root, style: { ...entry.root.style, width: "fill" } } });

/// Kinds the host does not draw that are one it does draw under another name.
export const ALIKE = {
  dialog: ["alert-dialog", (entry) => entry],
  "font-button": ["button", (entry) => ({ ...entry, root: { ...entry.root, parts: [{ name: "label", style: { whiteSpace: "nowrap" }, slot: "label", text: "None" }, { name: "size", slot: "size", text: "10" }] } })],
  "pane-divider": ["divider", (entry) => entry],
  "wide-button": ["button", wide],
};
