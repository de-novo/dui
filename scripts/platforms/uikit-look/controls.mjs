// One builder per control kind the UIKit host measured. Each reads its measured cases and
// returns the control's entry of rules/controls/uikit.v1.json. Every other kind comes from the
// `cupertino` look, which the table extends.
import { backButton, navigationBar, toolbar, toolbarButton } from "./bars.mjs";
import { button, buttonToggle } from "./buttons.mjs";
import { calendar } from "./calendar.mjs";
import { decoration } from "./calendar-marks.mjs";
import { datePicker } from "./dates.mjs";
import { emptyState } from "./empty.mjs";
import { field } from "./fields.mjs";
import { findBar } from "./find.mjs";
import { controlGroup, iconLabel, labeledValue, menuPicker } from "./layout.mjs";
import { groupBox } from "./group.mjs";
import { listRow } from "./list.mjs";
import { colorButton } from "./color-well.mjs";
import { loadingRing, scrollIndicator, textCursor } from "./live.mjs";
import { gauge } from "./meters.mjs";
import { expander } from "./outline.mjs";
import { pageDot, pageIndicator } from "./page-dots.mjs";
import { page } from "./page.mjs";
import { passwordField } from "./secret-fields.mjs";
import { plainButton } from "./plain-buttons.mjs";
import { progressRing } from "./ring.mjs";
import { divider, link, textLabel } from "./plain.mjs";
import { search, token } from "./search.mjs";
import { listSection } from "./sections.mjs";
import { segment, segmentedControl } from "./segments.mjs";
import { slider } from "./sliders.mjs";
import { rowCheck, rowHandle } from "./row-marks.mjs";
import { splitView } from "./split.mjs";
import { stepper } from "./steppers.mjs";
import { tabSidebar, tabSidebarItem } from "./sidebar.mjs";
import { tabBar, tabBarItem } from "./tabs.mjs";
import { table, tableRow } from "./table.mjs";
import { list, sectionHeader } from "./tables.mjs";
import { textArea } from "./text-area.mjs";
import { progress, toggle } from "./values.mjs";
import { pickerWheel } from "./wheels.mjs";

export const CONTROLS = {
  "back-button": backButton,
  button,
  "button-group": controlGroup,
  calendar,
  "calendar-decoration": decoration,
  chip: token,
  "color-button": colorButton,
  "date-picker": datePicker,
  divider,
  "drop-down-list": menuPicker,
  "empty-state": emptyState,
  expander,
  "find-bar": findBar,
  gauge,
  "group-box": groupBox,
  "icon-label": iconLabel,
  "labeled-value": labeledValue,
  link,
  list,
  "list-row": listRow,
  "list-section": listSection,
  "list-section-header": sectionHeader,
  "navigation-bar": navigationBar,
  page,
  "page-dot": pageDot,
  "page-indicator": pageIndicator,
  "password-field": passwordField,
  "picker-wheel": pickerWheel,
  "plain-button": plainButton,
  "progress-bar": progress,
  "progress-ring": progressRing,
  "refresh-indicator": loadingRing,
  "row-check": rowCheck,
  "row-handle": rowHandle,
  scrollbar: scrollIndicator,
  "search-field": search,
  segment,
  "segmented-control": segmentedControl,
  slider,
  "split-view": splitView,
  stepper,
  switch: toggle,
  "tab-bar": tabBar,
  "tab-bar-item": tabBarItem,
  "tab-sidebar": tabSidebar,
  "tab-sidebar-item": tabSidebarItem,
  table,
  "table-row": tableRow,
  "text-area": textArea,
  "text-cursor": textCursor,
  "text-field": field,
  "text-label": textLabel,
  toolbar,
  "toggle-button": buttonToggle,
  "toolbar-button": toolbarButton,
};
