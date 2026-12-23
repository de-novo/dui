// The kinds the Android host draws, each with its builder.
import { button, iconButton, toggleButton } from "./buttons.mjs";
import { checkbox, radioButton, toggle } from "./choices.mjs";
import { dropDown, searchField, textField } from "./fields.mjs";
import { divider, list, tab, tabStrip, textLabel, tooltip } from "./lists.mjs";
import { calendar, datePicker, timePicker, wheel } from "./pickers.mjs";
import { progressBar, ratingBar, slider } from "./ranges.mjs";

export const CONTROLS = {
  "autocomplete-field": (facts) => textField(facts, "autocomplete-field"),
  button,
  calendar,
  checkbox,
  "date-picker": datePicker,
  divider,
  "drop-down-list": dropDown,
  "icon-button": iconButton,
  list,
  "picker-wheel": wheel,
  "progress-bar": progressBar,
  "radio-button": radioButton,
  "rating-bar": ratingBar,
  "search-field": searchField,
  slider,
  switch: toggle,
  tab,
  "tab-strip": tabStrip,
  "text-field": textField,
  "text-label": textLabel,
  "time-picker": timePicker,
  "toggle-button": toggleButton,
  tooltip,
};
