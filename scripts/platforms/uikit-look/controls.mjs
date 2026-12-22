// One builder per control kind the UIKit host measured. Each reads its measured cases and
// returns the control's entry of rules/controls/uikit.v1.json. Every other kind comes from the
// `cupertino` look, which the table extends.
import { button } from "./buttons.mjs";
import { field, search } from "./fields.mjs";
import { controlGroup, iconLabel, labeledValue, menuPicker, splitView } from "./layout.mjs";
import { segment, segmentedControl } from "./segments.mjs";
import { progress, slider, stepper, toggle } from "./values.mjs";

export const CONTROLS = {
  button,
  "button-group": controlGroup,
  "drop-down-list": menuPicker,
  "icon-label": iconLabel,
  "labeled-value": labeledValue,
  "progress-bar": progress,
  "search-field": search,
  segment,
  "segmented-control": segmentedControl,
  slider,
  "split-view": splitView,
  stepper,
  switch: toggle,
  "text-field": field,
};
