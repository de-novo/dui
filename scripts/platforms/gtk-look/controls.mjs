// One builder per kind of control the GTK host drew. Each reads the measured cases and returns
// the entry of rules/controls/adwaita.v1.json.
import { button, colorButton, dropDown, link, menuButton, volumeButton } from "./buttons.mjs";
import { checkbox, radio, segment, segments, toggle } from "./choices.mjs";
import { numberField, passwordField, searchField, textArea, textField } from "./fields.mjs";
import { list, listRow, table, tableRow, treeItem } from "./lists.mjs";
import { aboutCredit, aboutDialog } from "./about.mjs";
import { appPicker, appRow } from "./app-picker.mjs";
import { fontPicker } from "./font-picker.mjs";
import { grid, gridCell, sectionTitle, treeExpander } from "./model-lists.mjs";
import { alertDialog, dialogAction, menu, menuBar, menuBarItem, menuItem, menuSeparator, popover } from "./overlays.mjs";
import { divider, expander, groupBox, image, label, messageBar, page, paneDivider, sidebar, sidebarItem, statusBar, tab, tabStrip, titleBar, toolbar, windowControls } from "./panes.mjs";
import { calendar, palette } from "./pickers.mjs";
import { shortcutLabel, shortcutsColumn, shortcutsGroup, shortcutsRow, shortcutsSection, shortcutsWindow } from "./shortcuts.mjs";
import { mark } from "./shared.mjs";
import { gtkWithLock as withLock, gtkWindow as appWindow, gtkTooltip as tooltip } from "../../../target/look-tools/look-facts.cjs";
import { gauge, progress, ring, scrollbar, slider } from "./ranges.mjs";

const PAGES = "keyboard-shortcuts-window-height-6";
/// A key is filled as a button is and has a darker line at its lower edge.
const keyCap = (facts) => ({ borderRadius: facts.radius(PAGES, "keyRadius"), background: facts.paint(PAGES, "key", "$text/0.1", { ground: "$window" }), boxShadow: `inset 0px -${facts.probe(PAGES, "keyLines.1.1")}px 0px 0px #00000010` });

const BUTTON = 3;
/// The parts that the windows with a title bar of their own share.
function windowParts(facts) {
  facts.paint(PAGES, "header", "$window");
  const bar = titleBar(facts).root;
  return {
    // The header of these windows has no color and no line of its own.
    bar: { ...bar, style: { alignItems: "center", height: bar.style.height, width: "fill", paddingX: facts.node(PAGES, "button", BUTTON).x - facts.node(PAGES, "headerbar").x, gap: 6 }, when: undefined },
    controls: windowControls(facts).root,
    line: "$border",
    inside: "$header",
  };
}

function keysWindow(facts) {
  const [button, icon] = [facts.node(PAGES, "button", BUTTON), 16];
  return shortcutsWindow(facts, {
    ...windowParts(facts),
    find: { name: "find", style: { alignItems: "center", justifyContent: "center", square: button.width }, parts: [mark("search", "search", { square: icon })] },
    page: { type: "bold", style: { background: facts.paint(PAGES, "pageOff", "$text/0.1", { ground: "$window" }) }, on: { background: facts.paint(PAGES, "pageOn", "$text/0.3", { ground: "$window" }) } },
  });
}

const LINK = "$linkInText";
export const CONTROLS = {
  tooltip: (facts) => tooltip(facts, "#000006cc"),
  window: (facts) => appWindow(facts, windowParts(facts)),
  "about-credit": (facts) => aboutCredit(facts, LINK),
  "about-dialog": (facts) => aboutDialog(facts, { ...windowParts(facts), edge: "$border over $window", ink: "$text", link: LINK }),
  "app-picker": (facts) => appPicker(facts, { edge: facts.paint("app-picker-dialog", "edge", "$border over $window"), ink: "$text" }),
  "app-row": (facts) => appRow(facts, { ink: facts.ink("app-picker-all", "label", "$text", 1), chosen: [{ if: ["selected"], style: { background: facts.paint("app-picker-all", "chosen", "$accent/0.25", { ground: "$view" }) } }] }),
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
    const { background, color } = button(facts, "icon-button").root.style;
    // Where the two ends of the search meet, both are painted.
    facts.paint("font-picker", "joint", "$text/0.1 over $text/0.1");
    return fontPicker(facts, {
      edge: facts.paint("font-picker", "edge", "$border"),
      ink: "$text",
      chosen: { background: facts.paint("font-picker", "chosen", "$accent/0.25", { ground: "$view" }) },
      filter: { style: { alignItems: "center", justifyContent: "center", borderRadius: facts.radius("button"), background, color } },
      bar: windowParts(facts).bar,
    });
  },
  gauge,
  "grid-cell": (facts) => gridCell(facts, { background: facts.paint("grid-list-view", "chosen", "$accent/0.25", { ground: "$view" }) }),
  "grid-list": (facts) => grid(facts, { background: facts.paint("grid-list-view", "view", "$view"), color: facts.ink("grid-list-view", "label", "$text") }),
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
  table: (facts) => table(facts),
  "table-row": tableRow,
  "text-area": textArea,
  "text-field": textField,
  "text-label": label,
  "title-bar": titleBar,
  "toggle-button": (facts) => button(facts),
  toolbar,
  tree: (facts) => table(facts, "tree"),
  "tree-expander": (facts) => treeExpander(facts),
  "tree-item": treeItem,
  "volume-button": volumeButton,
  "window-controls": windowControls,
};

const wide = (entry) => ({ ...entry, root: { ...entry.root, style: { ...entry.root.style, width: "fill" } } });

/// Kinds the host does not draw that are one it does draw under another name.
export const ALIKE = {
  dialog: ["alert-dialog", (entry) => entry],
  "font-button": ["icon-button", (entry) => ({ ...entry, root: { ...entry.root, parts: [{ name: "label", style: { whiteSpace: "nowrap" }, slot: "label", text: "None" }, { name: "size", slot: "size", text: "10" }] } })],
  "wide-button": ["icon-button", wide],
};
