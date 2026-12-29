// One builder per panel that iOS itself lays out, from the pictures of a simulated iPhone
// (rules/controls/measured/ios-panels.v1.json).
import { controlBuilder } from "../../../target/look-tools/look-facts.cjs";
import { bottomSheet } from "./bottom-sheet.mjs";
import { colorSheet } from "./color-sheet.mjs";
import { dictionarySheet } from "./dictionary-sheet.mjs";
import { filePanel } from "./file-panel.mjs";
import { fontSheet } from "./font-sheet.mjs";
import { launchScreen } from "./launch-screen.mjs";
import { editMenu } from "./edit-menu.mjs";
import { pasteButton } from "./paste.mjs";
import { shareSheet } from "./share-sheet.mjs";
import { formatItem, formatPanel, formatRow, formatStyle } from "./formats.mjs";

export const PANELS = {
  "action-sheet": controlBuilder("action-sheet"),
  "alert-dialog": controlBuilder("alert-dialog"),
  "dialog-action": controlBuilder("dialog-action"),
  "sheet-action": controlBuilder("sheet-action"),
  "bottom-sheet": bottomSheet,
  "color-picker": colorSheet,
  "font-picker": fontSheet,
  "dictionary-panel": dictionarySheet,
  menu: controlBuilder("menu"),
  "menu-item": controlBuilder("menu-item"),
  "menu-palette": controlBuilder("menu-palette"),
  "menu-separator": controlBuilder("menu-separator"),
  "menu-swatch": controlBuilder("menu-swatch"),
  "paste-button": pasteButton,
  "text-selection-toolbar": editMenu,
  popover: controlBuilder("popover"),
  "share-sheet": shareSheet,
  "file-picker": filePanel,
  "document-launch-screen": launchScreen,
  "text-format-panel": formatPanel,
  "text-format-row": formatRow,
  "text-format-item": formatItem,
  "text-format-style": formatStyle,
};
