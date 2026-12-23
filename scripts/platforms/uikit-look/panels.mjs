// One builder per panel that iOS itself lays out, from the pictures of a simulated iPhone
// (rules/controls/measured/ios-panels.v1.json).
import { formatItem, formatPanel, formatRow, formatStyle } from "./formats.mjs";

export const PANELS = {
  "text-format-panel": formatPanel,
  "text-format-row": formatRow,
  "text-format-item": formatItem,
  "text-format-style": formatStyle,
};
