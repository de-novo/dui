// Every kind the host drew in the design before Material 3, and the builder of its entry.
import {
  barCut,
  navigationBar,
  navigationDrawer,
  navigationDrawerItem,
  navigationRail,
  navigationRailItem,
  tab,
  tabBar,
  tabBarItem,
  tabStrip,
  toolbar,
} from "./bars.mjs";
import { button, floatingButton, segment, segmentedControl } from "./buttons.mjs";
import { checkbox, chip, radioButton, toggleSwitch } from "./choices.mjs";
import { dropDownList, textField } from "./fields.mjs";
import { menuButton, toolbarButton } from "../android-material-look/menu-actions.mjs";
import {
  alertDialog,
  badge,
  bottomSheet,
  card,
  divider,
  menu,
  menuItem,
  snackBar,
  tooltip,
} from "./panes.mjs";
import { datePicker, timeInput, timePicker } from "./pickers.mjs";
import { progressBar, progressRing, rangeSlider, slider } from "./ranges.mjs";

export const CONTROLS = {
  "alert-dialog": alertDialog,
  badge: badge,
  "bottom-sheet": bottomSheet,
  button: button,
  card: card,
  checkbox: checkbox,
  chip: chip,
  "date-picker": datePicker,
  divider: divider,
  "drop-down-list": dropDownList,
  "floating-action-button": floatingButton,
  menu: menu,
  "menu-button": menuButton,
  "menu-item": menuItem,
  "navigation-bar": navigationBar,
  "navigation-drawer": navigationDrawer,
  "navigation-drawer-item": navigationDrawerItem,
  "navigation-rail": navigationRail,
  "navigation-rail-item": navigationRailItem,
  "progress-bar": progressBar,
  "progress-ring": progressRing,
  "radio-button": radioButton,
  "range-slider": rangeSlider,
  segment: segment,
  "segmented-control": segmentedControl,
  slider: slider,
  "snack-bar": snackBar,
  switch: toggleSwitch,
  tab: tab,
  "tab-bar": tabBar,
  "tab-bar-item": tabBarItem,
  "tab-strip": tabStrip,
  "text-field": textField,
  "time-input": timeInput,
  "time-picker": timePicker,
  "toolbar-button": toolbarButton("$textPrimary"),
  toolbar: toolbar,
  tooltip: tooltip,
};

/// Plain geometry at the places the host shows.
export const GLYPHS = {
  barCut,
  // Two bars of 2 with square ends, which a line of the look does not have.
  chipCheck: {
    viewBox: "0 0 24 24",
    d: "M3.4 13.4L9 19L21 7L19.6 5.6L9 16.2L4.8 12Z",
    source: "drawn",
  },
  chipCircledCheck: {
    viewBox: "0 0 24 24",
    d: "M5.53 13.34L9.19 17L17.66 8.53",
    stroke: 1.5,
    source: "drawn",
  },
  chipClose: {
    viewBox: "0 0 18 18",
    d: "M9 1A8 8 0 0 1 9 17A8 8 0 0 1 9 1ZM5 6.13L7.87 9L5 11.87L6.13 13L9 10.13L11.87 13L13 11.87L10.13 9L13 6.13L11.87 5L9 7.87L6.13 5Z",
    source: "drawn",
  },
};
