// One builder per kind of control the GTK host drew in GTK's own theme. Each reads the measured
// cases and returns the entry of rules/controls/gtk.v1.json. A builder of ../gtk-look stands
// here where only the colors differ, which it checks against the pictures of this theme.
import { alertDialog, menuBarItem } from "../gtk-look/overlays.mjs";
import { paneDivider, statusBar } from "../gtk-look/panes.mjs";
import { GLYPHS as PLAIN } from "../gtk-look/glyphs.mjs";
import { aboutCredit, aboutDialog } from "../gtk-look/about.mjs";
import { appPicker, appRow } from "../gtk-look/app-picker.mjs";
import { fontPicker } from "../gtk-look/font-picker.mjs";
import { grid, gridCell, sectionTitle, treeExpander } from "../gtk-look/model-lists.mjs";
import { withLock } from "../gtk-look/lock.mjs";
import { button, colorButton, dialogAction, dropDown, link, menuButton, volumeButton } from "./buttons.mjs";
import { checkbox, radio, segment, segments, toggle } from "./choices.mjs";
import { numberField, passwordField, searchField, textArea, textField } from "./fields.mjs";
import { list, listRow, table, tableRow, tree, treeItem } from "./lists.mjs";
import { menu, menuBar, menuItem, menuSeparator, popover } from "./overlays.mjs";
import { divider, expander, groupBox, image, label, messageBar, page, sidebar, sidebarItem, tab, tabStrip, titleBar, toolbar, windowControls } from "./panes.mjs";
import { calendar, palette } from "./pickers.mjs";
import { shortcutLabel, shortcutsColumn, shortcutsGroup, shortcutsRow, shortcutsSection, shortcutsWindow } from "../gtk-look/shortcuts.mjs";
import { mark } from "../gtk-look/shared.mjs";
import { appWindow, tooltip } from "../gtk-look/window.mjs";
import { EDGE, SHADOW, flat, graded } from "./boxes.mjs";
import { gauge, progress, scrollbar, slider, spinner } from "./ranges.mjs";

const PAGES = "keyboard-shortcuts-window-height-6";
/// A key is a piece of the view with an edge of its own and a darker foot.
function keyCap(facts) {
  facts.paint(PAGES, "keyLines.0.2", "$keyLine");
  facts.paint(PAGES, "keyLines.2.2", "$keyFoot");
  return { border: EDGE, borderColor: "$keyLine", borderRadius: facts.radius(PAGES, "keyRadius"), background: facts.paint(PAGES, "key", "$view"), boxShadow: `inset 0px -${facts.probe(PAGES, "keyLines.2.1")}px 0px 0px $keyFoot` };
}

/// How a button looks in a window without the focus.
const away = (when) => when.filter(({ if: when }) => when.length === 1 && when[0] === "inactive");

/// The parts that the windows with a title bar of their own share.
function windowParts(facts) {
  // The buttons of the window reach over the padding of the bar.
  const right = (name) => facts.node(PAGES, name).x + facts.node(PAGES, name).width;
  return {
    bar: titleBar(facts).root,
    controls: { ...windowControls(facts).root, style: { ...windowControls(facts).root.style, marginEnd: right("windowhandle") - right("windowcontrols") } },
    line: "$line",
    inside: "$view",
  };
}

function keysWindow(facts) {
  const width = facts.node(PAGES, "button", 3).width;
  const { root: plain } = button(facts, "icon-button");
  const dimmed = [
    { if: ["inactive"], style: { ...flat(facts.paint(PAGES, "pageOff", "$window", { inactive: true })), borderColor: "$dimLine", boxShadow: "none", color: "$dimText" } },
    { if: ["inactive", "first"], style: { background: facts.paint(PAGES, "pageOn", "$onInactive", { inactive: true }) } },
  ];
  return shortcutsWindow(facts, {
    ...windowParts(facts),
    find: { name: "find", style: { ...plain.style, minWidth: 0, width, paddingX: 0 }, when: away(plain.when), parts: [mark("search", "search")] },
    sections: { type: "body", style: { border: EDGE, borderRadius: facts.radius("menu-button"), borderColor: "$line", boxShadow: SHADOW, ...graded("raised") }, when: away(plain.when) },
    page: { type: "body", style: { border: EDGE, borderColor: "$line", boxShadow: SHADOW, ...graded("raised") }, on: { ...flat("$on"), boxShadow: "none" }, away: dimmed },
  });
}

const LINK = "$link";
export const CONTROLS = {
  tooltip: (facts) => tooltip(facts, "#000000cc"),
  window: (facts) => appWindow(facts, { ...windowParts(facts), bare: true }),
  "about-credit": (facts) => aboutCredit(facts, LINK),
  "about-dialog": (facts) => aboutDialog(facts, { ...windowParts(facts), edge: "$line", ink: "$viewText", link: LINK }),
  "app-picker": (facts) => appPicker(facts, { edge: facts.paint("app-picker-all", "edge", "$line"), ink: "$viewText" }),
  "app-row": (facts) => appRow(facts, {
    ink: facts.ink("app-picker-all", "label", "$viewText", 3),
    chosen: [
      { if: ["selected"], style: { background: facts.paint("app-picker-all", "chosen", "$tableSelected"), color: facts.ink("app-picker-all", "label", "$onAccent", 1) } },
      // The list that has the focus shows its row in the color of the app.
      { if: ["selected", "focused"], style: { background: facts.paint("app-picker-dialog", "chosen", "$accent", { inactive: true }) } },
    ],
  }),
  "alert-dialog": alertDialog,
  button: (facts) => withLock(facts, button(facts)),
  calendar,
  checkbox,
  "color-button": colorButton,
  "color-picker": palette,
  "dialog-action": dialogAction,
  divider,
  "drop-down-list": dropDown,
  expander,
  "font-picker": (facts) => {
    const { style, when } = button(facts, "icon-button").root;
    return fontPicker(facts, {
      edge: facts.paint("font-picker", "edge", "$line"),
      ink: facts.ink("font-picker", "label", "$viewText", 2),
      chosen: { background: facts.paint("font-picker", "chosen", "$tableSelected"), color: facts.ink("font-picker", "label", "$onAccent", 1) },
      // The button beside the search draws the line between them.
      field: { borderRightWidth: 0 },
      filter: { style, when: away(when) },
      bar: windowParts(facts).bar,
    });
  },
  gauge,
  "grid-cell": (facts) => gridCell(facts, { background: facts.paint("grid-list-view", "chosen", "$accent"), color: facts.ink("grid-list-view", "label", "$onAccent", 1) }),
  "grid-list": (facts) => grid(facts, { background: facts.paint("grid-list-view", "view", "$view"), color: facts.ink("grid-list-view", "label", "$viewText") }),
  "group-box": groupBox,
  icon: image,
  "icon-button": (facts) => button(facts),
  "keyboard-shortcut-label": (facts) => shortcutLabel(facts, keyCap(facts)),
  "keyboard-shortcuts-column": shortcutsColumn,
  "keyboard-shortcuts-group": shortcutsGroup,
  "keyboard-shortcuts-row": (facts) => shortcutsRow(facts, keyCap(facts)),
  "keyboard-shortcuts-section": shortcutsSection,
  "keyboard-shortcuts-window": keysWindow,
  link,
  list,
  "list-row": listRow,
  "list-section-header": (facts) => sectionTitle(facts, { type: "body", ink: "$viewText" }),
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
  "pane-divider": (facts) => paneDivider(facts, "$line"),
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
  "tree-expander": (facts) => treeExpander(facts, "$viewText"),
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
