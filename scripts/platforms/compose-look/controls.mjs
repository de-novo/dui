// The controls of the `compose` look: each starts from the `material3` entry of its kind and
// adds, after that entry's own rules, the colors Compose's `…Defaults` answer in each state,
// so that they win. A kind `material3` does not describe is built from the measurements alone.
// Kinds not listed here come from `material3` unchanged.
import { navigationBar } from "./app-bars.mjs";
import { button, buttonGroup, splitButton, splitLeading, splitTrailing } from "./buttons.mjs";
import { datePicker } from "./dates.mjs";
import { answer, described, extend, part } from "./entries.mjs";
import { textField } from "./fields.mjs";
import { floatingButton, floatingMenu, floatingMenuItem } from "./floating-buttons.mjs";
import { DISC, iconButton } from "./icon-buttons.mjs";
import { listRow } from "./lists.mjs";
import { menu, menuGroup, menuItem, menuLabel, menuSeparator } from "./menus.mjs";
import { rail, railItem, tabBar, tabBarItem } from "./navigation.mjs";
import { dialog, scrim, tooltip } from "./overlays.mjs";
import { carousel, paneDivider } from "./panes.mjs";
import { progressBar, progressRing, progressShapes, refreshIndicator } from "./progress.mjs";
import { searchField, searchView } from "./search.mjs";
import { segment, segmentedControl } from "./segments.mjs";
import { rangeSlider, slider } from "./sliders.mjs";
import { timeInput, timePicker, timeScroll, wheel } from "./time.mjs";
import { toolbar } from "./toolbars.mjs";

/// A filter chip's container, label and border from `FilterChipDefaults` in its four states.
function chip(base, facts, tokens) {
  return extend(base, (entry) => {
    for (const selected of [false, true]) {
      for (const disabled of [false, true]) {
        const at = ["chip.filter-compose", selected && "selected", disabled && "disabled"].filter(Boolean).join("-");
        const color = (name) => tokens.of(answer(facts, at, (one) => one.colors[name]));
        const label = disabled ? "disabledLabel" : selected ? "selectedLabel" : "label";
        const fill = selected ? (disabled ? "disabledSelectedContainer" : "selectedContainer") : disabled ? "disabledContainer" : "container";
        entry.root.when.push({
          if: ["variant:filter", selected ? "selected" : "!selected", disabled ? "disabled" : "!disabled"],
          style: {
            background: color(fill),
            color: color(label),
            borderColor: tokens.of(answer(facts, at, (one) => one.border.color)),
          },
        });
      }
    }
  });
}

/// The box's outer size in the checkbox pictures (checkbox-compose-light@2x, row 24: the
/// border runs from 14 to 34 in the 48 dp frame): Compose centres its 2 dp stroke
/// (`CheckboxDefaults.StrokeWidth`) on an 18 dp square, so the box is 20 dp across.
const CHECKBOX_BOX = 20;

/// Compose's check, on the 24-unit grid of the mark: the centre lines of the 2 dp stroke in
/// checkbox-compose-checked-light@2x run along y = x + 6 and y = 22 − x in the box, from
/// about (3.6, 9.6) through (8, 14) to (16.5, 5.5); the grid starts 2 dp before the box.
const CHECK = { viewBox: "0 0 24 24", d: "M5.6 11.6L10 16L18.5 7.5", stroke: 2, source: "measured" };

/// The calendar of the button that goes back to it, on the 24-unit grid of an icon: the edges
/// in date-picker.input-compose-light@2x, columns 694 to 730 from row 162.
const CALENDAR = {
  viewBox: "0 0 24 24",
  d: "M3 6A2 2 0 0 1 5 4H6V2H8V4H16V2H18V4H19A2 2 0 0 1 21 6V20A2 2 0 0 1 19 22H5A2 2 0 0 1 3 20ZM5 9V20H19V9ZM7 11H9V13H7ZM11 11H13V13H11ZM15 11H17V13H15Z",
  source: "measured",
};

/// The glyphs of the table by name.
export const glyphs = (facts) => ({ composeCheck: CHECK, composeDisc: DISC, composeCalendar: CALENDAR, ...progressShapes(facts) });

/// The text styles Compose uses and `material3` does not have.
export const texts = (facts) => {
  const [headline, large] = ["two-rows", "large-flexible"].map((variant) => facts.cases[`navigation-bar.${variant}-compose`].parts.labels[0].text);
  const display = described(facts, "time-input-compose", (one) => one.text === "09").style;
  return Object.fromEntries(Object.entries({ headlineMedium: headline, displaySmall: large, displayMedium: display }).map(([name, style]) => [name, { style, source: "measured" }]));
};

/// Without a callback Compose leaves no room for a finger around a box or a ring
/// (`minimumInteractiveComponentSize` only comes with one), and it takes 2 dp on each side.
function onlyShown(root, facts, id) {
  const { width, height } = facts.cases[id].geometry.frame;
  const shown = (style) => ({ if: ["is:shown-only=1"], style });
  (root.when ??= []).push(shown({ minWidth: width, minHeight: height, minInteractiveSize: 0 }));
  (part(root, "touch").when ??= []).push(shown({ square: width }));
}

const radio = (base, facts) => extend(base, ({ root }) => onlyShown(root, facts, "part.radio_shown-compose"));

/// The box at its drawn size, and a disabled, checked box that keeps the color of the enabled
/// mark: `CheckboxDefaults` names a disabled mark color, but the pictures show the mark in
/// `checkedCheckmark` (in dark, #381e72 over the disabled box, not the surface).
function checkbox(base, facts, tokens) {
  return extend(base, (entry) => {
    onlyShown(entry.root, facts, "part.checkbox_shown-compose");
    const box = part(entry.root, "box");
    box.style.square = CHECKBOX_BOX;
    // The mark's 24-unit grid spans the box and 2 dp around it, as Compose draws the check
    // and the dash. The box's border is inside its edge, so the grid reaches past it.
    const border = (style) => style.border ?? 0;
    part(entry.root, "mark").glyph = "composeCheck";
    part(entry.root, "dash").glyph = "indeterminate";
    for (const name of ["mark", "dash"]) {
      const mark = part(entry.root, name);
      mark.style.inset = -2 - border(box.style);
      for (const rule of box.when.filter((one) => "border" in one.style)) {
        mark.when.push({ if: rule.if, style: { inset: -2 - border(rule.style) } });
      }
    }
    const mark = tokens.of(answer(facts, "checkbox-compose-checked-disabled", (one) => one.colors.checkedCheckmark));
    for (const name of ["mark", "dash"]) part(entry.root, name).when.push({ if: ["disabled"], style: { color: mark } });
  });
}

export const CONTROLS = {
  slider,
  button,
  "icon-button": iconButton,
  chip,
  checkbox,
  "radio-button": radio,
  "text-field": textField,
  segment,
  "segmented-control": segmentedControl,
  "progress-bar": progressBar,
  "progress-ring": progressRing,
  "split-button": splitButton,
  "split-button-leading": splitLeading,
  "split-button-trailing": splitTrailing,
  "button-group": buttonGroup,
  "floating-action-button": floatingButton,
  "floating-action-button-menu": floatingMenu,
  "floating-action-button-menu-item": floatingMenuItem,
  toolbar,
  "search-field": searchField,
  "search-view": searchView,
  "range-slider": rangeSlider,
  "refresh-indicator": refreshIndicator,
  "list-row": listRow,
  "tab-bar": tabBar,
  "tab-bar-item": tabBarItem,
  "navigation-rail": rail,
  "navigation-rail-item": railItem,
  "navigation-bar": navigationBar,
  menu,
  "menu-group": menuGroup,
  "menu-label": menuLabel,
  "menu-item": menuItem,
  "menu-separator": menuSeparator,
  tooltip,
  scrim,
  "pane-divider": paneDivider,
  carousel,
  dialog,
  "date-picker": datePicker,
  "time-picker": timePicker,
  "time-input": timeInput,
  "time-scroll": timeScroll,
  "picker-wheel": wheel,
};
