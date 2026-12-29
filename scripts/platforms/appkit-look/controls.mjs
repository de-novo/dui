// One builder per control kind. Each reads the measured cases of the AppKit host and
// returns the control's entry of rules/controls/appkit.v1.json.
import { appkitBuilder, appkitLayer } from "../../../target/look-tools/look-facts.cjs";
import { buttonGroup, toolbarButton, withToolbarSearch } from "./bars.mjs";
import { button, popup, pullDown, toggleButton } from "./buttons.mjs";
import { checkbox, radio, toggle } from "./choices.mjs";
import { calendar, dateField, datePicker } from "./dates.mjs";
import { combo, field, inSidebar, label, passwordField, search, textField } from "./fields.mjs";
import { ACCESSORY, ACCESSORY_OPEN, accessoryGauges } from "../accessory-gauge.mjs";
import { segment, segmentedControl, splitButton } from "./segments.mjs";
import { page, tabBar, tabItem } from "./tabs.mjs";
import { colorPanel } from "./color-panel.mjs";
import { colorWell } from "./colors.mjs";
import { touchBar, touchBarItem } from "./touch-bar.mjs";
import { navigationBar, toolbar, window } from "./window-bar.mjs";

export const CONTROLS = {
  "alert-dialog": appkitBuilder("alert-dialog"),
  "autocomplete-field": combo,
  "bottom-sheet": appkitBuilder("bottom-sheet"),
  button,
  "button-group": buttonGroup,
  calendar,
  carousel: appkitBuilder("carousel"),
  "carousel-item": appkitBuilder("carousel-item"),
  checkbox,
  "date-field": dateField,
  "date-picker": datePicker,
  divider: appkitBuilder("divider"),
  expander: appkitBuilder("expander"),
  "drop-down-list": (facts) => appkitLayer(facts, "condition-menu", popup(facts)),
  "circular-slider": appkitBuilder("circular-slider"),
  "column-browser": appkitBuilder("column-browser"),
  "browser-column": appkitBuilder("browser-column"),
  "browser-row": appkitBuilder("browser-row"),
  "find-bar": appkitBuilder("find-bar"),
  form: appkitBuilder("form"),
  gauge: (facts) => {
    const config = appkitBuilder("gauge-input")(facts);
    const parts = accessoryGauges(facts, config.colors, config.sizes);
    return appkitLayer(facts, "gauge", { config, parts, variant: ACCESSORY, open: ACCESSORY_OPEN });
  },
  "group-box": appkitBuilder("group-box"),
  "icon-label": appkitBuilder("icon-label"),
  "image-view": appkitBuilder("image-view"),
  list: appkitBuilder("list"),
  "list-row": appkitBuilder("list-row"),
  "list-section": appkitBuilder("list-section"),
  menu: appkitBuilder("menu"),
  "menu-button": pullDown,
  "menu-item": appkitBuilder("menu-item"),
  "menu-palette": appkitBuilder("menu-palette"),
  "menu-separator": appkitBuilder("menu-separator"),
  "menu-swatch": appkitBuilder("menu-swatch"),
  "navigation-bar": navigationBar,
  page,
  "path-control": appkitBuilder("path-control"),
  "path-item": appkitBuilder("path-item"),
  "password-field": (facts) => appkitLayer(facts, "card-field", passwordField(facts)),
  popover: appkitBuilder("popover"),
  "progress-bar": appkitBuilder("progress-bar"),
  "progress-ring": appkitBuilder("progress-ring"),
  "radio-button": radio,
  "radio-group": appkitBuilder("radio-group"),
  "radio-item": (facts) => appkitLayer(facts, "radio-item", radio(facts)),
  "rating-bar": appkitBuilder("rating-bar"),
  "rule-editor": appkitBuilder("rule-editor"),
  "rule-editor-row": appkitBuilder("rule-editor-row"),
  ruler: appkitBuilder("ruler"),
  "ruler-marker": appkitBuilder("ruler-marker"),
  scrollbar: appkitBuilder("scrollbar"),
  "search-field": (facts) => appkitLayer(facts, "search-field", withToolbarSearch(inSidebar(search(facts), facts), facts)),
  segment,
  "segmented-control": segmentedControl,
  slider: appkitBuilder("slider"),
  "split-button": splitButton,
  "split-view": appkitBuilder("split-view"),
  stepper: appkitBuilder("stepper"),
  suggestion: appkitBuilder("suggestion"),
  "swipe-action": appkitBuilder("swipe-action"),
  "swipe-actions": appkitBuilder("swipe-actions"),
  "suggestion-list": appkitBuilder("suggestion-list"),
  "suggestion-section": appkitBuilder("suggestion-section"),
  switch: toggle,
  "tab-bar": tabBar,
  "tab-bar-item": tabItem,
  "tab-sidebar": appkitBuilder("tab-sidebar"),
  "tab-sidebar-item": appkitBuilder("tab-sidebar-item"),
  table: appkitBuilder("table"),
  "table-column": appkitBuilder("table-column"),
  "table-row": appkitBuilder("table-row"),
  "text-area": appkitBuilder("text-area"),
  "text-label": (facts) => appkitLayer(facts, "condition-label", label(facts)),
  "text-field": (facts) => appkitLayer(facts, "field-variants", textField(facts)),
  "toggle-button": toggleButton,
  toolbar,
  "status-item": appkitBuilder("status-item"),
  "color-button": colorWell,
  "color-picker": colorPanel,
  "font-picker": appkitBuilder("font-picker"),
  drawer: appkitBuilder("drawer"),
  "token-field": (facts) => appkitLayer(facts, "token-field", field(facts)),
  "touch-bar": touchBar,
  "touch-bar-item": touchBarItem,
  "toolbar-button": toolbarButton,
  window,
};
