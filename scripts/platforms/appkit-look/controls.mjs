// One builder per control kind. Each reads the measured cases of the AppKit host and
// returns the control's entry of rules/controls/appkit.v1.json.
import { button, popup, pullDown, stepper, toggleButton } from "./buttons.mjs";
import { checkbox, radio, toggle } from "./choices.mjs";
import { divider, groupBox, row, window } from "./containers.mjs";
import { combo, field, label, search } from "./fields.mjs";
import { progress, ring, slider } from "./values.mjs";

export const CONTROLS = {
  "autocomplete-field": combo,
  button,
  checkbox,
  divider,
  "drop-down-list": (facts) => popup(facts),
  "group-box": groupBox,
  "list-row": row,
  "menu-button": pullDown,
  "password-field": (facts) => field(facts, "password-field"),
  "progress-bar": progress,
  "progress-ring": ring,
  "radio-button": radio,
  "search-field": search,
  slider,
  stepper,
  switch: toggle,
  "text-field": (facts) => field(facts),
  "text-label": label,
  "toggle-button": toggleButton,
  window,
};
