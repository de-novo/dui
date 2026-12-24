// Where the pictures of the Android host are read, by kind of view: a function of the picture
// and the case that returns named paints and corners. The places follow from the frames the
// views answer, so a view of another size is read at the same parts.

/// The colored box of a button stands this far inside the view; the rest is room to touch.
export const INSET = { x: 4, y: 6 };

const has = (one, state) => one.states.includes(state);
export const nodeOf = (one, name, at = 0) => one.parts.nodes.filter((node) => node.name === name).at(at);
const centre = ({ x, y, width, height }) => ({ x: x + width / 2, y: y + height / 2 });
const inner = ({ width, height }) => ({ x: INSET.x, y: INSET.y, width: width - 2 * INSET.x, height: height - 2 * INSET.y });

const button = (shot, one) => {
  const face = inner(one.geometry.frame);
  const fill = shot.paint({ x: face.x + face.width / 2, y: face.y + 2 });
  const plain = one.states.length === 0 || has(one, "disabled");
  return { fill, ...(plain && fill !== "#00000000" ? { radius: shot.radius(face) } : {}) };
};

const toggle = (shot, one) => {
  const face = inner(one.geometry.frame);
  return { ...button(shot, one), line: shot.paint({ x: face.x + face.width / 2, y: face.y + face.height - 1 }), column: shot.runs("y", face.x + 8, face.y + 0.5, face.y + face.height) };
};

/// The mark of a checkbox or a radio button in the middle of its target, and the round
/// highlight around it.
const choice = (shot, one) => {
  const target = nodeOf(one, one.kind === "checkbox" ? "CheckBox" : "RadioButton").drawables.button;
  const middle = centre(target);
  return {
    column: shot.runs("y", middle.x, target.y, target.y + target.height),
    ...(has(one, "focused") || has(one, "pressed") ? { halo: shot.paint({ x: middle.x, y: target.y + 4 }) } : {}),
  };
};

const toggleSwitch = (shot, one) => {
  const { track, thumb } = nodeOf(one, "Switch").drawables;
  const [middle, on] = [centre(thumb), has(one, "checked")];
  // Past the thumb and its shadow, and before the line gets round.
  const free = on ? track.x + 12 : track.x + track.width - 12;
  return {
    thumb: shot.paint(middle),
    track: shot.paint({ x: free, y: track.y + track.height / 2 }),
    row: shot.runs("x", middle.y, thumb.x, thumb.x + thumb.width),
    column: shot.runs("y", free, thumb.y, thumb.y + thumb.height),
  };
};

const slider = (shot, one) => {
  const { progress, thumb } = nodeOf(one, "SeekBar").drawables;
  // The line and the knob stand together, a little above the middle of what the view answers.
  const middle = { x: centre(thumb).x, y: 9 };
  return {
    fill: shot.paint({ x: progress.x + 4, y: middle.y }),
    track: shot.paint({ x: progress.x + progress.width - 10, y: middle.y }),
    thumb: shot.paint({ x: middle.x, y: middle.y + (has(one, "disabled") ? 3 : 0) }),
    across: shot.runs("y", middle.x, middle.y - 18, middle.y + 18),
    column: shot.runs("y", progress.x + progress.width - 4, 0, one.geometry.frame.height),
  };
};

const bar = (shot, one) => {
  const { width, height } = one.geometry.frame;
  return {
    column: shot.runs("y", width - 4, 0, height),
    ...(has(one, "indeterminate") ? { row: shot.runs("x", height / 2, 0, width) } : { fill: shot.paint({ x: 4, y: height / 2 }), track: shot.paint({ x: width - 4, y: height / 2 }), radius: shot.radius({ x: 0, y: height / 2 - 2, width, height: 4 }) }),
    ...("secondary" in (one.numbers ?? {}) ? { secondary: shot.paint({ x: width / 2, y: height / 2 }) } : {}),
  };
};

/// The arc of a ring: its stroke on the left side, and where it starts and ends in turns
/// from the top, clockwise. The gap of the moment that is drawn lies on the right side.
const ring = (shot, one) => {
  const middle = one.geometry.frame.width / 2;
  const row = shot.runs("x", middle, 0, middle);
  const [start, stroke] = row.find(([, length, paint]) => length > 1 && paint.length === 7);
  const radius = middle - start - stroke / 2;
  const steps = 720;
  const opacity = (step) => {
    const angle = (step / steps) * 2 * Math.PI;
    const paint = shot.paint({ x: middle + radius * Math.sin(angle), y: middle - radius * Math.cos(angle) });
    return parseInt(paint.slice(7) || "ff", 16) / 255;
  };
  const gap = Array.from({ length: steps }, (_, step) => ({ step, ink: opacity(step) })).filter(({ ink }) => ink < 1);
  const clear = gap.filter(({ ink }) => ink === 0).map(({ step }) => step);
  // A pixel at an end counts by its opacity.
  const ink = (side) => gap.filter(({ step }) => side(step)).reduce((sum, one) => sum + one.ink, 0);
  return { row, from: (gap.at(-1).step + 1 - ink((step) => step > clear.at(-1))) / steps, to: 1 + (gap[0].step + ink((step) => step < clear[0])) / steps };
};

const stars = (shot, one) => {
  const { width, height } = one.geometry.frame;
  const size = width / 5;
  return { full: shot.paint({ x: size / 2, y: size / 2 }), empty: shot.paint({ x: width - size / 2, y: size / 2 }), star: shot.mark({ x: 0, y: 0, width: size, height }) };
};

const field = (shot, one) => {
  const { width, height } = one.geometry.frame;
  return { column: shot.runs("y", width / 2, height - 12, height), row: shot.runs("x", height - 9, 0, width) };
};

const search = (shot, one) => {
  const { width, height } = one.geometry.frame;
  const icon = nodeOf(one, "ImageView").frame;
  return { icon: shot.mark(icon), ...(has(one, "expanded") ? { column: shot.runs("y", width / 2, height - 12, height), row: shot.runs("x", height - 0.75, 0, width) } : {}) };
};

const dropDown = (shot, one) => {
  const { width, height } = one.geometry.frame;
  return { arrow: shot.mark({ x: width - 40, y: 0, width: 40, height }), ...(has(one, "focused") || has(one, "pressed") ? { halo: shot.paint({ x: width - 38, y: height / 2 }) } : {}) };
};

const line = (shot) => ({ fill: shot.paint({ x: 20, y: 0 }) });
const strip = (shot, one) => ({ column: shot.runs("y", 5, 0, one.geometry.frame.height), row: shot.runs("x", one.geometry.frame.height - 1, 0, one.geometry.frame.width) });
const list = (shot, one) => ({ column: shot.runs("y", 4, 0, one.geometry.frame.height) });
const wheel = (shot, one) => ({ column: shot.runs("y", 5, 0, one.geometry.frame.height) });
const tooltip = (shot, one) => {
  const box = nodeOf(one, "TextView").frame;
  return { fill: shot.paint({ x: box.x + box.width / 2, y: box.y + 1 }), radius: shot.radius(box) };
};

const surface = (shot, one) => {
  const box = { x: 0, y: 0, ...one.geometry.frame };
  return { fill: shot.paint({ x: box.width / 2, y: 4 }), radius: shot.radius(box) };
};

const calendar = (shot, one) => {
  const month = nodeOf(one, "SimpleMonthView").frame;
  const buttons = one.parts.nodes.filter(({ name }) => name === "ImageButton").map(({ frame }) => shot.mark({ x: frame.x + 8, y: frame.y + 8, width: 32, height: 32 }));
  const step = (month.width - 40) / 7;
  const { firstWeekday, index } = one.numbers;
  const at = firstWeekday + index;
  const chosen = { x: month.x + 20 + step * ((at % 7) + 0.5), y: month.y + 118 + 40 * Math.floor(at / 7) };
  return { arrows: buttons, chosen: shot.runs("x", chosen.y - 12, chosen.x - 22, chosen.x + 22), ...(one.kind === "date-picker" ? { header: shot.paint({ x: 340, y: 2 }) } : {}) };
};

const clock = (shot, one) => {
  const area = nodeOf(one, "RadialTimePickerView").frame;
  const middle = centre(area);
  return {
    header: shot.paint({ x: 4, y: 4 }),
    dial: shot.paint({ x: middle.x + 30, y: middle.y + 10 }),
    column: shot.runs("y", middle.x + 1, area.y, middle.y + 6),
    row: shot.runs("x", middle.y + 14, area.x, middle.x),
    keyboard: shot.mark(nodeOf(one, "ImageButton").frame),
  };
};

/// A button of a bar: its round highlight, near the edge as for a checkbox.
const spot = (shot, one) => {
  const { x, y } = centre(one.parts.nodes[0].drawables.image ?? { x: 0, y: 0, ...one.geometry.frame });
  return has(one, "focused") || has(one, "pressed") ? { halo: shot.paint({ x, y: y - 18 }) } : {};
};

/// The corner of a badge that has no picture: two colors with a slanted border.
const badge = (shot, one) => {
  const { width, height } = one.geometry.frame;
  if (one.slots?.content) return {};
  const steps = Array.from({ length: 2 * width }, (_, step) => step / 2);
  const leg = (name) => width - steps.find((x) => shot.paint({ x, y: height - 0.5 }) === name);
  const [edge, inner] = [shot.paint({ x: width - 0.5, y: height - 13 }), shot.paint({ x: width - 1, y: height - 1 })];
  return { edge, inner, corner: { edge: leg(edge), corner: leg(inner) } };
};

const popup = (shot, one) => {
  const { width, height } = one.geometry.frame;
  return { fill: shot.paint({ x: width - 10, y: height - 10 }), row: shot.runs("x", height - 10, 0, width), column: shot.runs("y", width - 10, 0, height) };
};

const scroll = (shot, one) => {
  const lying = one.variant === "horizontal";
  const { width, height } = one.geometry.frame;
  return { thumb: shot.paint(lying ? { x: 4, y: height - 2 } : { x: width - 2, y: 4 }), across: lying ? shot.runs("y", 4, height - 12, height) : shot.runs("x", 4, width - 12, width) };
};

const gallery = (shot, one) => ({ beside: shot.paint({ x: nodeOf(one, "View").frame.x + 4, y: 20 }) });

const player = (shot, one) => {
  const line = nodeOf(one, "SeekBar").drawables.progress;
  const at = line.x + line.width * one.numbers.value;
  return {
    panel: shot.paint({ x: 2, y: 2 }),
    // Between the two marks of the button at the start, on the line around them.
    edge: shot.paint({ x: 31, y: 34 }),
    track: shot.paint({ x: line.x + line.width - 10, y: line.y + line.height / 2 }),
    bar: shot.runs("y", line.x + 10, line.y, line.y + line.height),
    knob: shot.runs("y", at, line.y, line.y + line.height),
  };
};

const separator = (shot, one) => {
  const { x, y } = nodeOf(one, "ImageView").frame;
  return { line: shot.paint({ x: x + 20, y }) };
};

/// A picker made of wheels draws them as `picker-wheel` does, whose pictures are read.
const unlessWheels = (probe) => (shot, one) => (one.variant === "spinner" ? {} : probe(shot, one));

export const PROBES = {
  avatar: badge,
  "back-button": spot,
  "menu-button": spot,
  "toolbar-button": spot,
  popover: popup,
  toast: surface,
  scrollbar: scroll,
  carousel: gallery,
  "media-controls": player,
  "menu-separator": separator,
  "alert-dialog": surface,
  menu: surface,
  button,
  "icon-button": button,
  "toggle-button": toggle,
  checkbox: choice,
  "radio-button": choice,
  switch: toggleSwitch,
  slider,
  "progress-bar": bar,
  "progress-ring": ring,
  "rating-bar": stars,
  "text-field": field,
  "autocomplete-field": field,
  "search-field": search,
  "drop-down-list": dropDown,
  divider: line,
  "tab-strip": strip,
  list,
  "picker-wheel": wheel,
  tooltip,
  calendar,
  "date-picker": unlessWheels(calendar),
  "time-picker": unlessWheels(clock),
};
