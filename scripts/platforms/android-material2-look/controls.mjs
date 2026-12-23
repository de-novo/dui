// Every kind the host drew in the design before Material 3, and the builder of its entry.
import {
  navigationBar,
  navigationDrawer,
  navigationDrawerItem,
  navigationRail,
  navigationRailItem,
  tab,
  tabBar,
  tabBarItem,
  tabStrip,
} from "./bars.mjs";
import { button, floatingButton, segment, segmentedControl } from "./buttons.mjs";
import { checkbox, chip, radioButton, toggleSwitch } from "./choices.mjs";
import { textField } from "./fields.mjs";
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
  "floating-action-button": floatingButton,
  menu: menu,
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
  tooltip: tooltip,
};

/// Plain geometry at the places the host shows.
export const GLYPHS = {
  chipCheck: {
    viewBox: "0 0 24 24",
    d: "M4.1 12.7L9 17.6L20.3 6.3",
    stroke: 2,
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
