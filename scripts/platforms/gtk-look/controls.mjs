// The table host enumerates these callbacks in Rust registration order.
import { gtkAlias, gtkControls } from "../../../target/look-tools/look-facts.cjs";

export const CONTROLS = gtkControls(false);
export const ALIKE = {
  dialog: ["alert-dialog", gtkAlias("dialog")],
  "font-button": ["icon-button", gtkAlias("font-button")],
  "wide-button": ["icon-button", gtkAlias("wide-button")],
};
