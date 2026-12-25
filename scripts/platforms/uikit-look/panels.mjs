// One builder per panel that iOS itself lays out, from the pictures of a simulated iPhone
// (rules/controls/measured/ios-panels.v1.json).
import { actionSheet, alertAction, alertDialog } from "./alert.mjs";
import { bottomSheet } from "./bottom-sheet.mjs";
import { colorSheet } from "./color-sheet.mjs";
import { dictionarySheet } from "./dictionary-sheet.mjs";
import { filePanel } from "./file-panel.mjs";
import { fontSheet } from "./font-sheet.mjs";
import { launchScreen } from "./launch-screen.mjs";
import { editMenu } from "./edit-menu.mjs";
import { menuPalette, menuSwatch } from "./menu-palettes.mjs";
import { menu, menuItem, menuSeparator } from "./menus.mjs";
import { pasteButton } from "./paste.mjs";
import { popover } from "./popover.mjs";
import { shareSheet } from "./share-sheet.mjs";
import { formatItem, formatPanel, formatRow, formatStyle } from "./formats.mjs";

export const PANELS = {
  "action-sheet": actionSheet,
  "alert-dialog": alertDialog,
  "dialog-action": alertAction,
  "sheet-action": alertAction,
  "bottom-sheet": bottomSheet,
  "color-picker": colorSheet,
  "font-picker": fontSheet,
  "dictionary-panel": dictionarySheet,
  menu,
  "menu-item": menuItem,
  "menu-palette": menuPalette,
  "menu-separator": menuSeparator,
  "menu-swatch": menuSwatch,
  "paste-button": pasteButton,
  "text-selection-toolbar": editMenu,
  popover,
  "share-sheet": shareSheet,
  "file-picker": filePanel,
  "document-launch-screen": launchScreen,
  "text-format-panel": formatPanel,
  "text-format-row": formatRow,
  "text-format-item": formatItem,
  "text-format-style": formatStyle,
};
