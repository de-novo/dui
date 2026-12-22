// One builder per control kind the UIKit host measured. Each reads its measured cases and
// returns the control's entry of rules/controls/uikit.v1.json. Every other kind comes from the
// `cupertino` look, which the table extends.
import { button } from "./buttons.mjs";
import { field, search } from "./fields.mjs";
import { controlGroup, iconLabel, labeledValue, menuPicker, splitView } from "./layout.mjs";
import { progress, slider, toggle } from "./values.mjs";

export const CONTROLS = {
  button,
  "button-group": controlGroup,
  "drop-down-list": menuPicker,
  "icon-label": iconLabel,
  "labeled-value": labeledValue,
  "progress-bar": progress,
  "search-field": search,
  slider,
  "split-view": splitView,
  switch: toggle,
  "text-field": field,
};
