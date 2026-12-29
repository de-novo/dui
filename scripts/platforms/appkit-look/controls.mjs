// One builder per control kind. Each reads the measured cases of the AppKit host and
// returns the control's entry of rules/controls/appkit.v1.json.
import { appkitBuilder } from "../../../target/look-tools/look-facts.cjs";
import { buttonGroup, toolbarButton, withToolbarSearch } from "./bars.mjs";
import { button, popup, pullDown, toggleButton } from "./buttons.mjs";
import { checkbox, radio, toggle } from "./choices.mjs";
import { calendar, dateField, datePicker } from "./dates.mjs";
import { alert } from "./dialogs.mjs";
import { combo, inSidebar, label, passwordField, search, textField } from "./fields.mjs";
import { conditionField, conditionLabel, conditionMenu, ruleEditor, ruleRow } from "./rules.mjs";
import { browserColumn, browserRow, columnBrowser } from "./browser.mjs";
import { findBar, sheet } from "./find.mjs";
import { gauge, rating } from "./levels.mjs";
import { list, listRow, listSection } from "./lists.mjs";
import { menu, menuItem, menuSeparator, popover } from "./menus.mjs";
import { menuPalette, menuSwatch } from "./palettes.mjs";
import { iconLabel } from "./icon-label.mjs";
import { pathControl, pathItem } from "./paths.mjs";
import { radioGroup, radioItem } from "./radio-group.mjs";
import { ruler, rulerMarker } from "./rulers.mjs";
import { scrollbar } from "./scrollbars.mjs";
import { scrubber, scrubberItem } from "./scrubbers.mjs";
import { segment, segmentedControl, splitButton } from "./segments.mjs";
import { splitView } from "./splits.mjs";
import { stepper } from "./steppers.mjs";
import { table, tableColumn, tableRow } from "./tables.mjs";
import { tabSidebar, tabSidebarItem } from "./tab-sidebar.mjs";
import { page, tabBar, tabItem } from "./tabs.mjs";
import { colorPanel } from "./color-panel.mjs";
import { drawer } from "./drawer.mjs";
import { expander } from "./disclosure.mjs";
import { fontPanel } from "./font-panel.mjs";
import { formEntry } from "./forms.mjs";
import { cardField, form } from "./swiftui-forms.mjs";
import { colorWell } from "./colors.mjs";
import { statusItem } from "./status-item.mjs";
import { suggestion, suggestionList, suggestionSection, withSuggestions } from "./suggestions.mjs";
import { swipeAction, swipeActions, withSwipeActions } from "./swipes.mjs";
import { textArea } from "./text-area.mjs";
import { tokenField } from "./token-field.mjs";
import { touchBar, touchBarItem } from "./touch-bar.mjs";
import { navigationBar, toolbar, window } from "./window-bar.mjs";
import { circularSlider } from "./circular-slider.mjs";
import { progress, ring, slider } from "./values.mjs";

export const CONTROLS = {
  "alert-dialog": alert,
  "autocomplete-field": combo,
  "bottom-sheet": sheet,
  button,
  "button-group": buttonGroup,
  calendar,
  carousel: scrubber,
  "carousel-item": scrubberItem,
  checkbox,
  "date-field": dateField,
  "date-picker": datePicker,
  divider: appkitBuilder("divider"),
  expander,
  "drop-down-list": (facts) => conditionMenu(popup(facts), facts),
  "circular-slider": circularSlider,
  "column-browser": columnBrowser,
  "browser-column": browserColumn,
  "browser-row": browserRow,
  "find-bar": findBar,
  form,
  gauge,
  "group-box": appkitBuilder("group-box"),
  "icon-label": iconLabel,
  "image-view": appkitBuilder("image-view"),
  list,
  "list-row": listRow,
  "list-section": listSection,
  menu,
  "menu-button": pullDown,
  "menu-item": menuItem,
  "menu-palette": menuPalette,
  "menu-separator": menuSeparator,
  "menu-swatch": menuSwatch,
  "navigation-bar": navigationBar,
  page,
  "password-field": (facts) => cardField(passwordField(facts)),
  "path-control": pathControl,
  "path-item": pathItem,
  popover,
  "progress-bar": progress,
  "progress-ring": ring,
  "radio-button": radio,
  "radio-group": radioGroup,
  "radio-item": radioItem,
  "rating-bar": rating,
  "rule-editor": ruleEditor,
  "rule-editor-row": ruleRow,
  ruler,
  "ruler-marker": rulerMarker,
  scrollbar,
  "search-field": (facts) => withSuggestions(withToolbarSearch(inSidebar(search(facts), facts), facts), facts, "search", ["size", "variant"]),
  segment,
  "segmented-control": segmentedControl,
  slider,
  "split-button": splitButton,
  "split-view": splitView,
  stepper,
  suggestion,
  "swipe-action": swipeAction,
  "swipe-actions": swipeActions,
  "suggestion-list": suggestionList,
  "suggestion-section": suggestionSection,
  switch: toggle,
  "tab-bar": tabBar,
  "tab-bar-item": tabItem,
  "tab-sidebar": tabSidebar,
  "tab-sidebar-item": tabSidebarItem,
  table,
  "table-column": tableColumn,
  "table-row": (facts) => withSwipeActions(tableRow(facts), facts),
  "text-area": textArea,
  "text-field": (facts) => cardField(withSuggestions(formEntry(conditionField(textField(facts)), facts), facts)),
  "text-label": (facts) => conditionLabel(label(facts), facts),
  "toggle-button": toggleButton,
  toolbar,
  "status-item": statusItem,
  "color-button": colorWell,
  "color-picker": colorPanel,
  "font-picker": fontPanel,
  drawer,
  "token-field": tokenField,
  "touch-bar": touchBar,
  "touch-bar-item": touchBarItem,
  "toolbar-button": toolbarButton,
  window,
};
