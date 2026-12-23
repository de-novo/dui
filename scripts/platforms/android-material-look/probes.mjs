// Where the pictures of Material Components for Android are read, by kind of view, for what no
// view answers: the parts of a track, the lines of a field and the highlight around a mark.
const row = (shot, one, y) => shot.runs("x", y, 0, one.geometry.frame.width);
const column = (shot, one, x) => shot.runs("y", x, 0, one.geometry.frame.height);
const middle = ({ geometry: { frame } }) => ({
  x: frame.width / 2,
  y: frame.height / 2,
});
const has = (one, ...states) => states.some((state) => one.states.includes(state));

const across = (shot, one) => ({ row: row(shot, one, middle(one).y) });
const track = (shot, one) => ({
  ...across(shot, one),
  column: column(shot, one, 40),
});

/// A line under the field, or around it: read where no text and no icon stands.
const field = (shot, one) => ({ column: column(shot, one, middle(one).x) });

/// The round highlight reaches 20dp from the middle of the mark; it is read near its top, or
/// next to the track of a switch, which covers the rest.
const highlighted =
  (x, up = 18) =>
  (shot, one) => ({
    ...across(shot, one),
    ...(has(one, "pressed", "focused")
      ? { halo: shot.paint({ x: x(one), y: middle(one).y - up }) }
      : {}),
  });

const tabs = (shot, one) => {
  const { height } = one.geometry.frame;
  const { frame } = one.parts.labels[0];
  return {
    column: shot.runs("y", frame.x + frame.width / 2, height - 6, height),
    row: shot.runs("x", height - 1.5, 0, 120),
  };
};

const plate = (shot, one) => {
  const { frame } = one.parts.nodes.at(-1);
  const box = one.parts.nodes.at(-1).drawables.background;
  return {
    fill: shot.paint({ x: frame.x + 4, y: frame.y + frame.height / 2 }),
    radius: shot.radius(box),
  };
};

/// A whole surface: its color beside its edge, and its corners.
const surface = (shot, one) => {
  const { frame } = one.geometry;
  return {
    fill: shot.paint({ x: frame.width / 2, y: frame.height - 5 }),
    radius: shot.radius({ x: 0, y: 0, ...frame }),
  };
};

const drawer = (shot, one) => ({
  ...surface(shot, one),
  row: row(shot, one, 14),
  chosen: column(shot, one, 180),
});

const splitButton = (shot, one) => ({
  row: row(shot, one, 16),
  middle: row(shot, one, 34),
});

const loading = (shot, one) => ({
  ground: shot.paint({ x: middle(one).x, y: 3 }),
  mark: shot.paint(middle(one)),
  row: row(shot, one, middle(one).y),
});

/// A chosen day stands in the sixth column of the second week, whose middle is `y`.
const dates = (shot, one) => {
  const y = one.variant === "range" ? 297 : 296;
  return one.variant?.includes("input")
    ? surface(shot, one)
    : {
        ...surface(shot, one),
        row: row(shot, one, y),
        column: column(shot, one, 276),
        // The chosen year stands in the last column of the first row.
        ...(one.variant === "years" && { chosen: row(shot, one, 202) }),
      };
};

/// Where a button of a picker takes a touch. It is read above what stands in its middle, where
/// the circle of a finger is whole first.
const TOUCHED = {
  toggle: "mtrl_picker_header_toggle|material_timepicker_mode_button",
  month: "month_navigation_fragment_toggle",
  previous: "month_navigation_previous",
  next: "month_navigation_next",
  hour: "material_hour_tv",
  minute: "material_minute_tv",
  am: "material_clock_period_am_button",
  pm: "material_clock_period_pm_button",
};
function touched(shot, one) {
  const part = Object.keys(one.numbers ?? {}).find((name) => name.startsWith("touched-"))?.slice(8);
  if (!part) return undefined;
  const ids = TOUCHED[part].split("|");
  const { x, y, width } = one.parts.nodes.find(({ id }) => ids.includes(id)).frame;
  return { touched: shot.paint({ x: x + width / 2, y: y + 9 }) };
}
const orTouched = (probe) => (shot, one) => touched(shot, one) ?? probe(shot, one);

/// The hand points at the nine of the dial or at the thirty, so a row or a column cuts it.
const clock = (shot, one) => ({
  ...surface(shot, one),
  hourBox: shot.paint({ x: one.variant === "twenty-four" ? 50 : 30, y: 65 }),
  minuteBox: shot.paint({ x: 170, y: 65 }),
  chosenHalf: shot.paint({ x: 260, y: one.variant === "pm" ? 120 : 65 }),
  halves: column(shot, one, 260),
  ...(one.kind === "time-picker" && {
    dial: row(shot, one, 298),
    hand: column(shot, one, one.variant ? 150 : 120),
  }),
});

const search = (shot, one) => ({
  ground: shot.paint({ x: 180, y: 200 }),
  column: column(shot, one, 200),
});

export const PROBES = {
  "bottom-sheet": (shot, one) => ({
    ...surface(shot, one),
    column: column(shot, one, 180),
  }),
  checkbox: highlighted((one) => (one.texts?.title ? 16 : 24)),
  carousel: (shot, one) => ({ row: row(shot, one, 80) }),
  chip: (shot, one) => ({
    ...across(shot, one),
    column: column(shot, one, 10),
  }),
  "date-picker": orTouched(dates),
  "drop-down-list": field,
  "floating-action-button": surface,
  "icon-button": across,
  "list-row": surface,
  "menu-item": (shot, one) => ({ fill: shot.paint(middle(one)) }),
  "navigation-drawer": drawer,
  "progress-bar": across,
  "progress-ring": (shot, one) =>
    one.states.includes("indeterminate")
      ? loading(shot, one)
      : { column: column(shot, one, middle(one).x) },
  "radio-button": highlighted(() => 16),
  "range-slider": track,
  "search-view": search,
  slider: track,
  "split-button": splitButton,
  switch: highlighted(
    (one) => one.geometry.frame.width - 52 + (one.states.includes("checked") ? 36 : 16),
    16.5,
  ),
  "tab-strip": tabs,
  "text-field": field,
  "time-input": clock,
  "time-picker": orTouched(clock),
  toolbar: (shot, one) => ({
    ...surface(shot, one),
    row: row(shot, one, 32),
  }),
  tooltip: plate,
};
