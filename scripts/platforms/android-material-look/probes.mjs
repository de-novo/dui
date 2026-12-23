// Where the pictures of Material Components for Android are read, by kind of view, for what no
// view answers: the parts of a track, the lines of a field and the highlight around a mark.
const row = (shot, one, y) => shot.runs("x", y, 0, one.geometry.frame.width);
const column = (shot, one, x) =>
  shot.runs("y", x, 0, one.geometry.frame.height);
const middle = ({ geometry: { frame } }) => ({
  x: frame.width / 2,
  y: frame.height / 2,
});
const has = (one, ...states) =>
  states.some((state) => one.states.includes(state));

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

export const PROBES = {
  checkbox: highlighted((one) => (one.texts?.title ? 16 : 24)),
  chip: (shot, one) => ({
    ...across(shot, one),
    column: column(shot, one, 10),
  }),
  "icon-button": across,
  "progress-bar": across,
  "progress-ring": (shot, one) => ({
    column: column(shot, one, middle(one).x),
  }),
  "radio-button": highlighted(() => 16),
  "range-slider": track,
  slider: track,
  switch: highlighted(
    (one) =>
      one.geometry.frame.width -
      52 +
      (one.states.includes("checked") ? 36 : 16),
    16.5,
  ),
  "tab-strip": tabs,
  "text-field": field,
  tooltip: plate,
};
