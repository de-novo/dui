// The kinds the Android host draws, each with its builder.
import { backButton, menuButton, toolbar, toolbarButton, zoomButton } from "./actions.mjs";
import { button, iconButton, toggleButton } from "./buttons.mjs";
import { checkbox, radioButton, toggle } from "./choices.mjs";
import { dropDown, searchField, textField } from "./fields.mjs";
import { divider, list, listRow, tab, tabStrip, textLabel, tooltip } from "./lists.mjs";
import { mediaControls } from "./panels.mjs";
import { calendar, datePicker, timePicker, wheel } from "./pickers.mjs";
import { dialog, menu, menuItem } from "./windows.mjs";
import { progressBar, progressRing, ratingBar, slider } from "./ranges.mjs";
import { avatar, carousel, link, menuSeparator, popover, scrollbar, toast } from "./surfaces.mjs";

export const CONTROLS = {
  "alert-dialog": dialog,
  "autocomplete-field": (facts) => textField(facts, "autocomplete-field"),
  avatar,
  "back-button": backButton,
  button,
  calendar,
  carousel,
  checkbox,
  "date-picker": datePicker,
  dialog,
  divider,
  "drop-down-list": dropDown,
  "icon-button": iconButton,
  link,
  list,
  "list-row": listRow,
  "media-controls": mediaControls,
  menu,
  "menu-button": menuButton,
  "menu-item": menuItem,
  "menu-separator": menuSeparator,
  "picker-wheel": wheel,
  popover,
  "progress-bar": progressBar,
  "progress-ring": progressRing,
  "radio-button": radioButton,
  "rating-bar": ratingBar,
  scrollbar,
  "search-field": searchField,
  slider,
  switch: toggle,
  tab,
  "tab-strip": tabStrip,
  "text-field": textField,
  "text-label": textLabel,
  "time-picker": timePicker,
  toast,
  "toggle-button": toggleButton,
  toolbar,
  "toolbar-button": toolbarButton,
  tooltip,
  "zoom-button": zoomButton,
};
