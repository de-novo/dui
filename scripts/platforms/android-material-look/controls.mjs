// Every kind whose look differs from `material3`, and the builder of its entry.
import {
  bottomSheet,
  listRow,
  navigationDrawer,
  navigationDrawerItem,
  toolbar,
} from "./bars.mjs";
import {
  button,
  floatingButton,
  iconButton,
  splitButton,
  splitButtonLeading,
  splitButtonTrailing,
} from "./buttons.mjs";
import {
  checkbox,
  chip,
  radioButton,
  segment,
  segmentedControl,
  toggleSwitch,
} from "./choices.mjs";
import { searchField, textField } from "./fields.mjs";
import {
  alertDialog,
  badge,
  menuItem,
  navigationBar,
  navigationRail,
  navigationRailItem,
  snackBar,
  tab,
  tabBar,
  tabBarItem,
  tabStrip,
  tooltip,
} from "./panes.mjs";
import { progressBar, progressRing, rangeSlider, slider } from "./ranges.mjs";

export const CONTROLS = {
  "alert-dialog": alertDialog,
  badge: badge,
  "bottom-sheet": bottomSheet,
  button: button,
  checkbox: checkbox,
  chip: chip,
  "floating-action-button": floatingButton,
  "icon-button": iconButton,
  "list-row": listRow,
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
  "search-field": searchField,
  segment: segment,
  "segmented-control": segmentedControl,
  slider: slider,
  "snack-bar": snackBar,
  "split-button": splitButton,
  "split-button-leading": splitButtonLeading,
  "split-button-trailing": splitButtonTrailing,
  switch: toggleSwitch,
  tab: tab,
  "tab-bar": tabBar,
  "tab-bar-item": tabBarItem,
  "tab-strip": tabStrip,
  "text-field": textField,
  toolbar: toolbar,
  tooltip: tooltip,
};

/// Plain geometry at the places the host shows.
export const GLYPHS = {
  materialCheck: {
    viewBox: "0 0 18 18",
    d: "M3.85 9.2L7.05 12.4L14.2 5.25",
    stroke: 2,
    source: "drawn",
  },
  materialChipCheck: {
    viewBox: "0 0 18 18",
    d: "M4.25 9.9L7 12.65L13.15 6.5",
    stroke: 1.06,
    source: "drawn",
  },
  materialDash: { viewBox: "0 0 18 18", d: "M4 8H14V10H4Z", source: "drawn" },
  materialError: {
    viewBox: "0 0 24 24",
    d: "M12 2A10 10 0 0 1 12 22A10 10 0 0 1 12 2ZM11 7V13H13V7ZM11 15V17H13V15Z",
    source: "drawn",
  },
};
