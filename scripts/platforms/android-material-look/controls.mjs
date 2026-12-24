// Every kind whose look differs from `material3`, and the builder of its entry.
import { barCut, bottomSheet, listRow, navigationDrawer, navigationDrawerItem, toolbar } from "./bars.mjs";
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
import { datePicker } from "./dates.mjs";
import { dropDownList, searchField, textField } from "./fields.mjs";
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
import { menuButton, toolbarButton } from "./menu-actions.mjs";
import { carousel, searchView } from "./pages.mjs";
import { materialWave, progressBar, progressRing, rangeSlider, slider } from "./ranges.mjs";
import { timeInput, timePicker } from "./times.mjs";

export const CONTROLS = {
  "alert-dialog": alertDialog,
  badge: badge,
  "bottom-sheet": bottomSheet,
  button: button,
  carousel: carousel,
  checkbox: checkbox,
  chip: chip,
  "date-picker": datePicker,
  "drop-down-list": dropDownList,
  "floating-action-button": floatingButton,
  "icon-button": iconButton,
  "list-row": listRow,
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
  "search-field": searchField,
  "search-view": searchView,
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
  "time-input": timeInput,
  "time-picker": timePicker,
  "toolbar-button": toolbarButton("$onSurface"),
  toolbar: toolbar,
  tooltip: tooltip,
};

/// Plain geometry at the places the host shows.
export const GLYPHS = {
  materialWave: materialWave(),
  barCut,
  materialBack: {
    viewBox: "0 0 24 24",
    d: "M20 11H7.8L13.4 5.4L12 4L4 12L12 20L13.4 18.6L7.8 13H20Z",
    source: "drawn",
  },
  materialCalendar: {
    viewBox: "0 0 24 24",
    d: "M2 5A2 2 0 0 1 4 3H5V1H7V3H17V1H19V3H20A2 2 0 0 1 22 5V21A2 2 0 0 1 20 23H4A2 2 0 0 1 2 21ZM4 8V21H20V8Z",
    source: "drawn",
  },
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
  materialChevronLeft: {
    viewBox: "0 0 24 24",
    d: "M15.4 7.4L14 6L8 12L14 18L15.4 16.6L10.8 12Z",
    source: "drawn",
  },
  materialChevronRight: {
    viewBox: "0 0 24 24",
    d: "M8.6 7.4L10 6L16 12L10 18L8.6 16.6L13.2 12Z",
    source: "drawn",
  },
  materialClock: {
    viewBox: "0 0 24 24",
    d: "M12 2A10 10 0 0 1 12 22A10 10 0 0 1 12 2ZM12 4A8 8 0 0 0 12 20A8 8 0 0 0 12 4ZM11 6H13V12L17 14.9L16 16.3L11 13Z",
    source: "drawn",
  },
  materialClose: {
    viewBox: "0 0 24 24",
    d: "M6.4 5L12 10.6L17.6 5L19 6.4L13.4 12L19 17.6L17.6 19L12 13.4L6.4 19L5 17.6L10.6 12L5 6.4Z",
    source: "drawn",
  },
  materialDash: { viewBox: "0 0 18 18", d: "M4 8H14V10H4Z", source: "drawn" },
  materialEdit: {
    viewBox: "0 0 24 24",
    d: "M3 17.25V21H6.75L17.8 9.95L14.05 6.2ZM15.15 5.1L17 3.25Q17.7 2.95 18.4 3.25L20.7 5.6Q21 6.3 20.7 7.05L18.9 8.85Z",
    source: "drawn",
  },
  materialError: {
    viewBox: "0 0 24 24",
    d: "M12 2A10 10 0 0 1 12 22A10 10 0 0 1 12 2ZM11 7V13H13V7ZM11 15V17H13V15Z",
    source: "drawn",
  },
  materialKeyboard: {
    viewBox: "0 0 24 24",
    d: "M2 7A2 2 0 0 1 4 5H20A2 2 0 0 1 22 7V17A2 2 0 0 1 20 19H4A2 2 0 0 1 2 17ZM5 8V10H7V8ZM8 8V10H10V8ZM11 8V10H13V8ZM14 8V10H16V8ZM17 8V10H19V8ZM5 11V13H7V11ZM8 11V13H10V11ZM11 11V13H13V11ZM14 11V13H16V11ZM17 11V13H19V11ZM8 15V17H16V15Z",
    source: "drawn",
  },
};
