// The kinds the Android host draws, each with its builder.
import { button, iconButton, toggleButton } from "./buttons.mjs";
import { checkbox, radioButton, toggle } from "./choices.mjs";
import { dropDown, searchField, textField } from "./fields.mjs";
import { divider, list, listRow, tab, tabStrip, textLabel, tooltip } from "./lists.mjs";
import { calendar, datePicker, timePicker, wheel } from "./pickers.mjs";
import { dialog, menu, menuItem } from "./windows.mjs";
import { progressBar, progressRing, ratingBar, slider } from "./ranges.mjs";

export const CONTROLS = {
  "alert-dialog": dialog,
  "autocomplete-field": (facts) => textField(facts, "autocomplete-field"),
  button,
  calendar,
  checkbox,
  "date-picker": datePicker,
  dialog,
  divider,
  "drop-down-list": dropDown,
  "icon-button": iconButton,
  list,
  "list-row": listRow,
  menu,
  "menu-item": menuItem,
  "picker-wheel": wheel,
  "progress-bar": progressBar,
  "progress-ring": progressRing,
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
