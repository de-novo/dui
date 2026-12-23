// The pickers of a date and of a time: the shapes are those of the newer design, in other colors
// and with a header in the accent color over the choice of a date.
import { datePicker as date } from "../android-material-look/dates.mjs";
import { inks } from "../android-material-look/dialogs.mjs";
import { timeInput as input, timePicker as time } from "../android-material-look/times.mjs";

const QUIET = "$onSurface/0.6";
/// How opaque a pointer, a finger and the focus are.
const TOUCH = [0.04, 0.1, 0.12];
const [ACCENT, INK] = ["$primary", "$onSurface"];

const DATES = {
  ground: "$picker",
  header: "$primary",
  title: { ink: "$onPrimary", upper: true },
  quiet: QUIET,
  weekday: "$textPrimary",
  day: "$dialogTitle",
  year: "$dialogTitle",
  thisYear: "$dialogTitle",
  bar: "$primary/0.12",
  line: "$onSurface",
  corner: 4,
  arrow: 4,
  touched: { colors: inks(ACCENT, TOUCH), corner: 4 },
};

/// The boxes of the hour and the minute are chips and have their colors.
const TIMES = {
  ground: "$surface",
  title: { ink: QUIET, upper: true },
  mode: "$pickerMode",
  caption: "$textSecondary",
  box: { ground: "$chip", ink: "$onChip", corner: 4 },
  chosen: { ground: "$chipChosen", ink: "$primary" },
  typed: { ink: "$textPrimary", line: "$onSurface/0.38" },
  half: { ground: "$primary/0.24", ink: "$primary", line: "$textPrimary/0.38" },
  dial: "$textPrimary/0.12",
  onHand: "$onPrimary",
  touched: {
    mode: inks(INK, TOUCH),
    box: inks(INK, TOUCH, ACCENT),
    chosen: inks(INK, TOUCH, ACCENT),
    half: inks(ACCENT, TOUCH),
    chosenHalf: inks(ACCENT, TOUCH),
  },
};

export const datePicker = (from) => date(from, DATES);
export const timePicker = (from) => time(from, TIMES);
export const timeInput = (from) => input(from, TIMES);
