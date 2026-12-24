// Where the pictures of the GTK host are read, by kind of control: a function of the picture,
// the case and its scene that returns named paints, corners and marks. The places follow from
// the frames GTK gives its nodes, so a control of another size is read at the same parts.

export const nodesOf = (one, name) => one.parts.nodes.filter((node) => node.name === name).map(({ frame }) => frame);
export const nodeOf = (one, name, at = 0) => {
  const frame = nodesOf(one, name).at(at);
  if (!frame) throw new Error(`${one.kind} has no ${name}`);
  return frame;
};

const whole = (one) => ({ x: 0, y: 0, ...one.geometry.frame });
const centre = ({ x, y, width, height }) => ({ x: x + width / 2, y: y + height / 2 });
const has = (one, ...states) => states.some((state) => one.states.includes(state));
const plain = (one) => !has(one, "focused");

/// A box filled with one color: read above its text and below its focus ring.
function boxAt(shot, one, frame) {
  const middle = frame.x + frame.width / 2;
  const fill = shot.paint({ x: middle, y: frame.y + 3.5 });
  const inked = one.parts.labels[0]?.frame ?? nodesOf(one, "image")[0];
  return {
    fill,
    ...(inked ? { strength: shot.strongest(inked) } : {}),
    ...(plain(one) && fill !== "#00000000" ? { radius: shot.radius(frame) } : {}),
    ...(has(one, "focused") ? { ring: shot.paint({ x: middle, y: frame.y + 1 }), ringOutside: shot.paint({ x: middle, y: frame.y - 2 }) } : {}),
  };
}

const box = (shot, one) => boxAt(shot, one, whole(one));

const field = (shot, one) => {
  const progress = one.parts.nodes.filter(({ name }) => name === "progress").at(-1)?.frame;
  const icons = nodesOf(one, "image").map((frame) => shot.mark(frame));
  return {
    ...box(shot, one),
    ...(progress ? { progress: shot.paint({ x: progress.x + 2, y: progress.y + 1 }) } : {}),
    ...(icons.length ? { icons } : {}),
  };
};

const number = (shot, one) => {
  const buttons = nodesOf(one, "button");
  return {
    ...boxAt(shot, one, { ...whole(one), width: nodeOf(one, "text").width }),
    lines: buttons.map(({ x }) => shot.paint({ x: x + 0.5, y: 17 })),
    icons: nodesOf(one, "image").map((frame) => shot.mark(frame)),
  };
};

const toggle = (shot, one) => {
  const knob = nodeOf(one, "slider");
  const middle = one.geometry.frame.width / 2;
  return {
    track: shot.paint({ x: middle, y: 1.5 }),
    knob: shot.paint(centre(knob)),
    under: shot.paint({ x: knob.x + knob.width / 2, y: knob.y + knob.height + 0.5 }),
    ...(has(one, "focused") ? { ringOutside: shot.paint({ x: middle, y: -2 }) } : {}),
  };
};

const choice = (node) => (shot, one) => {
  const frame = nodeOf(one, node);
  const middle = centre(frame);
  const inner = { x: frame.x + 3, y: frame.y + 3, width: frame.width - 6, height: frame.height - 6 };
  return {
    edge: shot.paint({ x: middle.x, y: frame.y + 1 }),
    fill: shot.paint({ x: middle.x, y: frame.y + 2.5 }),
    ...(has(one, "checked", "mixed") ? { mark: shot.mark(inner) } : {}),
    ...(plain(one) ? { radius: shot.radius(frame) } : { ring: shot.paint({ x: one.geometry.frame.width / 2, y: 1 }), ringRadius: shot.radius(whole(one)) }),
  };
};

const slider = (shot, one) => {
  const [trough, knob, highlight] = ["trough", "slider", "highlight"].map((name) => nodeOf(one, name));
  const upright = trough.height > trough.width;
  const at = (along) => (upright ? { x: trough.x + 2, y: trough.y + along } : { x: trough.x + along, y: trough.y + 2 });
  const long = upright ? trough.height : trough.width;
  const [fill] = nodesOf(one, "fill");
  return {
    trough: shot.paint(at(long - 10)),
    highlight: shot.paint(centre({ ...highlight, width: Math.min(highlight.width, 20) })),
    knob: shot.paint(centre(knob)),
    ...(fill ? { level: shot.paint(at(fill.width - 5)) } : {}),
    ...(nodesOf(one, "indicator").length ? { indicator: shot.paint(centre(nodeOf(one, "indicator"))) } : {}),
    ...(has(one, "focused") ? { ring: shot.runs("y", knob.x + knob.width / 2, knob.y - 5, knob.y + 5) } : {}),
  };
};

const bar = (fill) => (shot, one) => {
  const trough = nodeOf(one, "trough");
  // The first block of a gauge with steps, and the one that lies on the others of a smooth one.
  const done = nodeOf(one, fill, one.variant === "discrete" ? 0 : -1);
  const y = trough.y + trough.height / 2;
  return {
    track: shot.paint({ x: trough.x + trough.width - 10, y }),
    fill: shot.paint({ x: done.x + 10, y }),
    radius: shot.radius(trough),
  };
};

const lined = (places) => (shot) => Object.fromEntries(Object.entries(places).map(([name, [x, y]]) => [name, shot.paint({ x, y })]));

const page = (shot, one) => {
  const tab = nodeOf(one, "tab");
  return {
    ...lined({ edge: [200, 0.5], side: [0.5, 60], header: [200, 20], headerLine: [200, 37.5], body: [200, 60] })(shot),
    line: shot.runs("y", tab.x + 2, tab.y + 25, tab.y + tab.height).at(-1),
  };
};

const sidebar = (shot, one) => {
  const row = nodeOf(one, "row");
  return { selected: shot.paint({ x: 80, y: row.y + 5 }), radius: shot.radius(row), line: shot.paint({ x: one.geometry.frame.width - 0.5, y: 80 }) };
};

/// The opacity of the shadow around a box, from its edge outwards, above, beside and below it.
const shadowOf = (shot, { width, height }) => {
  const steps = [...Array(16).keys()].map((at) => at / 2 + 0.25);
  const read = (place) => steps.map((step) => Math.round(shot.opacity(place(step)) * 1000) / 1000);
  return { above: read((step) => ({ x: width / 2, y: -step })), beside: read((step) => ({ x: width + step, y: height / 2 })), below: read((step) => ({ x: width / 2, y: height + step })) };
};

const popup = (shot, one) => {
  const [first, second] = [nodeOf(one, "contents"), one.parts.nodes.find(({ name }) => name === "separator")?.frame];
  return {
    fill: shot.paint({ x: first.width / 2, y: 3 }),
    radius: shot.shadowedRadius(first),
    shadow: shadowOf(shot, first),
    ...(second ? { separator: shot.paint({ x: 60, y: second.y + 0.5 }) } : {}),
    ...(has(one, "hovered") ? { hovered: shot.paint({ x: 90, y: nodeOf(one, "modelbutton").y + 16 }), itemRadius: shot.radius(nodeOf(one, "modelbutton")) } : {}),
  };
};

const infoBar = (shot, one) => ({ ...lined({ fill: [200, 20], line: [200, 38.5] })(shot), close: shot.mark(nodeOf(one, "image")) });

const calendar = (shot, one) => {
  const labels = one.parts.nodes.filter(({ name }) => name === "label").map(({ frame }) => frame);
  // Two labels name the month and the year and seven the weekdays; three days of March come
  // before the first of April.
  const day = labels[2 + 7 + one.numbers.firstWeekday + one.numbers.index];
  return {
    ...lined({ edge: [60, 0.5], view: [30, 200], headerLine: [100, 35.5] })(shot),
    current: shot.paint({ x: day.x + day.width / 2, y: day.y + 1.5 }),
    currentRadius: shot.radius(day),
    arrows: nodesOf(one, "image").map((frame) => shot.mark(frame)),
  };
};

const windowControls = (shot, one) => {
  const buttons = nodesOf(one, "button").map((frame) => ({ x: frame.x + 5, y: frame.y + 5, width: 24, height: 24 }));
  return {
    circle: shot.paint({ x: buttons[0].x + 12, y: buttons[0].y + 2.5 }),
    marks: buttons.map((frame) => shot.mark({ x: frame.x + 4, y: frame.y + 4, width: 16, height: 16 })),
  };
};

const dialog = (shot, one) => {
  const [cancel] = nodesOf(one, "button");
  return { fill: shot.paint({ x: 30, y: 5 }), action: shot.paint({ x: cancel.x + 40, y: cancel.y + 3.5 }), actionRadius: shot.radius(cancel) };
};

/// Where a progress cell begins and ends: its part that is done and the rest, between the gaps.
const barOf = (shot, one, { x, y }) => {
  const end = one.geometry.frame.width;
  const view = shot.color({ x: x + 0.5, y });
  const runs = shot.runs("x", y, x, end).filter(([, , color]) => color !== view);
  const last = runs.at(-1);
  return { start: runs[0][0] - x, end: end - last[0] - last[1] };
};

/// Below the header the tree draws its cells itself, without nodes: the marks of its arrow, of
/// the two numbers in the second column, and of the arrow of the sorted column.
const tree = (shot, one) => {
  if (one.source.includes("Spinner")) return { spokes: [[120, 3], [114, 9], [120, 15]].map(([x, y]) => shot.paint({ x, y })) };
  // A tree without a header has no cell of a known place.
  if (!nodesOf(one, "button").length) return { view: shot.paint({ x: one.geometry.frame.width - 10, y: one.geometry.frame.height - 5 }) };
  const cell = { x: nodeOf(one, "button").x, y: one.geometry.frame.height - 5 };
  const [second, head] = [nodeOf(one, "button"), nodesOf(one, "sort-indicator").at(0)];
  const row = (at) => ({ x: second.x + 1, y: second.height + 1 + at * 22, width: 60, height: 20 });
  return {
    ...lined({ view: [230, 45], headerLine: [110, 30.5] })(shot),
    arrow: shot.mark({ x: 0, y: second.height + 1, width: 20, height: 20 }),
    ...(one.source.includes("Progress") ? { fill: shot.paint({ ...cell, x: cell.x + 5 }), track: shot.paint({ ...cell, x: one.geometry.frame.width - 5 }), bar: barOf(shot, one, cell) } : { numbers: [shot.mark(row(0)), shot.mark(row(1))] }),
    ...(head ? { sorted: shot.mark(head) } : {}),
  };
};

const swatch = (shot, one) => {
  const outer = whole(one);
  const inner = { x: outer.x + 5, y: outer.y + 5, width: outer.width - 10, height: outer.height - 10 };
  return { ...box(shot, one), swatch: shot.paint(centre(inner)), swatchRadius: shot.radius(inner) };
};

/// The palette of the color chooser, or its editor: the corners of the color and of the field, and
/// a line of the plane where the plane is black.
const chooser = (shot, one) => {
  if (!nodesOf(one, "plane").length) return nodesOf(one, "grid").length && nodesOf(one, "label").length ? { radius: shot.radius(nodeOf(one, "overlay")), add: shot.paint({ x: 10, y: nodeOf(one, "box", 1).y + 5 }) } : {};
  const [plane, entry] = [nodeOf(one, "plane"), nodeOf(one, "entry")];
  const lines = shot.runs("y", plane.x + 0.5, plane.y, plane.y + plane.height).filter(([, , color]) => color !== "#000000");
  return { swatchRadius: shot.radius(nodeOf(one, "colorswatch")), entry: shot.paint({ x: entry.x + 5, y: entry.y + 3.5 }), entryRadius: shot.radius(entry), line: lines[0]?.at(-1) };
};
/// The frame of a window that the screen draws without a compositor, a key of the first row and
/// the buttons of the pages.
const shortcutsWindow = (shot, one) => {
  const { width, height } = one.geometry.frame;
  const key = nodeOf(one, "label", 1);
  const pages = one.parts.nodes.filter(({ classes }) => classes?.includes("circular") && classes.includes("toggle")).map(({ frame }) => frame);
  const beside = { x: key.x + 6, y: key.y + key.height / 2 };
  return {
    frame: shot.runs("x", height / 2, 0, 8),
    key: shot.paint(beside),
    keyLines: shot.runs("y", key.x + 8, key.y, key.y + key.height + 1),
    keyRadius: shot.radius(key),
    header: shot.paint({ x: width / 4, y: 30 }),
    ...(pages.length ? { pageOn: shot.paint({ x: pages[0].x + 16, y: pages[0].y + 4 }), pageOff: shot.paint({ x: pages[1].x + 16, y: pages[1].y + 4 }) } : {}),
  };
};

/// The dialog about an app: the frame of the window, the page that scrolls, and the name while it
/// is selected.
const aboutApp = (shot, one) => {
  const [view, name] = [nodesOf(one, "scrolledwindow")[0], one.parts.labels[0].frame];
  return {
    frame: shot.runs("x", one.geometry.frame.height / 2, 0, 8),
    selected: shot.paint({ x: name.x + 1, y: name.y + 1 }),
    ...(view ? { edge: shot.paint({ x: view.x + 10, y: view.y + 0.5 }), view: shot.paint({ x: view.x + 3, y: view.y + 3 }) } : {}),
  };
};

const divided = (shot, one) => ({ lines: shot.runs(one.variant === "vertical" ? "x" : "y", 40, 0, one.numbers?.wide ? 5 : 1) });

/// The list of applications in a line, and the row that is selected.
const appList = (shot, one) => {
  const [frame, row] = [nodeOf(one, "scrolledwindow"), nodesOf(one, "row")[0]];
  const right = frame.x + frame.width - 10;
  return {
    edge: shot.paint({ x: right, y: frame.y + 0.5 }),
    view: shot.paint({ x: right, y: frame.y + 3 }),
    ...(row ? { chosen: shot.paint({ x: right, y: row.y + row.height / 2 }) } : {}),
  };
};

/// The line between the two ends of the search, that around the list, and the chosen font.
const fontList = (shot, one) => {
  const [button, frame] = [nodeOf(one, "button"), nodeOf(one, "scrolledwindow")];
  const chosen = nodesOf(one, "row")[one.numbers.scrolled];
  return {
    joint: shot.paint({ x: button.x + 0.5, y: button.height / 2 }),
    edge: shot.paint({ x: frame.width / 2, y: frame.y + 0.5 }),
    chosen: shot.paint({ x: frame.width / 2, y: chosen.y + chosen.height / 2 }),
  };
};

/// The second cell of an icon view, which draws its cells itself, without nodes: the run of its
/// own color between the first and the third one, past its corners.
const iconCell = (shot, height) => {
  const chosen = shot.color({ x: 90, y: 10 });
  const filled = (axis, across, from, to) => {
    const runs = shot.runs(axis, across, from, to).filter(([, , color]) => color === chosen);
    const [first, last] = [runs[0], runs.at(-1)];
    return [first[0], last[0] + last[1] - first[0]];
  };
  const [x, width] = filled("x", 17, 70, 140);
  const [y, high] = filled("y", x + 10, 0, height);
  return { x, y, width, height: high };
};

/// The view, and the chosen cell beside what it holds.
const gridView = (shot, one) => {
  const cell = nodesOf(one, "child")[1] ?? iconCell(shot, one.geometry.frame.height);
  return { view: shot.paint({ x: 1, y: 1 }), cell, chosen: shot.paint({ x: cell.x + cell.width / 2, y: cell.y + 2 }), radius: shot.radius(cell) };
};

export const PROBES = {
  "about-dialog": aboutApp,
  "app-picker": appList,
  "alert-dialog": dialog,
  button: box,
  calendar,
  checkbox: choice("check"),
  "color-button": swatch,
  "color-picker": chooser,
  divider: (shot, one) => ({ line: shot.paint(centre(whole(one))) }),
  "drop-down-list": (shot, one) => ({ ...box(shot, one), arrow: shot.mark(nodeOf(one, "arrow")) }),
  expander: (shot, one) => ({ arrow: shot.mark(nodeOf(one, "expander")) }),
  gauge: bar("block"),
  "font-picker": fontList,
  "group-box": (shot, one) => ({ edge: shot.paint({ x: 200, y: 0.5 }), radius: shot.radius(whole(one)) }),
  "icon-button": box,
  "keyboard-shortcuts-window": shortcutsWindow,
  link: box,
  "grid-list": gridView,
  list: (shot, one) => ({ ...lined({ view: [200, 10] })(shot), ...(nodesOf(one, "expander").length ? { arrow: shot.mark(nodeOf(one, "expander")) } : {}) }),
  "list-row": (shot) => lined({ fill: [200, 11] })(shot),
  menu: popup,
  "menu-bar": (shot) => lined({ line: [150, 26.5], fill: [150, 10] })(shot),
  "menu-button": (shot, one) => ({ ...box(shot, one), ...(nodesOf(one, "arrow").length ? { arrow: shot.mark(nodeOf(one, "arrow")) } : {}) }),
  "message-bar": infoBar,
  "navigation-sidebar": sidebar,
  "number-field": number,
  page,
  "pane-divider": divided,
  "password-field": field,
  popover: popup,
  "progress-bar": bar("progress"),
  "radio-button": choice("radio"),
  scrollbar: (shot, one) => {
    const { x, y, width, height } = { ...whole(one), ...one.parts.nodes.find(({ name }) => name === "slider").content };
    return { thumb: shot.paint(centre({ x, y, width, height })), radius: shot.radius({ x, y, width, height }) };
  },
  "search-field": field,
  "segmented-control": (shot, one) => ({
    fills: nodesOf(one, "button").map(({ x }) => shot.paint({ x: x + 20, y: 17 })),
    joints: nodesOf(one, "button").slice(1).map(({ x }) => shot.paint({ x: x + 0.5, y: 17 })),
    radius: shot.radius({ ...whole(one), width: 134 }),
    ...(one.numbers?.attention === undefined && !one.source.includes("attention") ? {} : { dot: shot.mark({ x: 215.5, y: 1, width: 14, height: 12 }) }),
  }),
  slider,
  switch: toggle,
  "tab-strip": (shot) => lined({ header: [200, 20] })(shot),
  table: (shot, one) => ({ ...lined({ view: [230, 15], selected: [230, 47], row: [230, 80] })(shot), ...(nodesOf(one, "sort-indicator").length ? { sorted: shot.mark(nodeOf(one, "sort-indicator")) } : {}) }),
  "text-area": (shot, one) => ({ fill: shot.paint(centre(whole(one))) }),
  "text-field": field,
  "title-bar": lined({ fill: [30, 20], line: [30, 46.5], side: [0.5, 20] }),
  "toggle-button": box,
  tooltip: (shot, one) => ({ edge: shot.paint({ x: one.geometry.frame.width / 2, y: 0.5 }), fill: shot.paint({ x: 4, y: one.geometry.frame.height / 2 }), radius: shot.radius(whole(one)) }),
  toolbar: lined({ fill: [200, 24], line: [200, 0.5] }),
  tree,
  "volume-button": box,
  window: (shot, one) => ({ frame: shot.runs("x", one.geometry.frame.height - 30, 0, 8) }),
  "window-controls": windowControls,
};
