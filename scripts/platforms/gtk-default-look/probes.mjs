// What the pictures of GTK's own theme are read for besides the probes of ../gtk-look: its boxes
// have an edge, a fill that is graded from top to bottom, and a line below them. A column down
// each box says all three.
import { nodeOf, nodesOf } from "../gtk-look/probes.mjs";

const EDGE = 1;
/// Places in the fill: below the top edge, in the middle, and at and above the bottom edge.
const NEAR = 0.25;
const LOW = 1.25;

/// The paints down a box at `across` of it: of both edges, of the fill, and of the line below.
function column(shot, { x, y, width, height }, across = width / 2) {
  const at = (down) => shot.paint({ x: x + across, y: y + down });
  return {
    edge: [at(EDGE / 2), at(height - EDGE / 2)],
    fill: [at(EDGE + NEAR), at(height / 2), at(height - EDGE - LOW), at(height - EDGE - NEAR)],
    below: at(height + EDGE / 2),
  };
}

const whole = (one) => ({ x: 0, y: 0, ...one.geometry.frame });
/// Left of the text and the icons, right of the corner.
const BESIDE = 7;
const boxed = (shot, one) => ({ column: column(shot, whole(one), BESIDE) });
const choice = (node) => (shot, one) => ({ column: column(shot, nodeOf(one, node)) });

const toggle = (shot, one) => {
  const knob = nodeOf(one, "slider");
  const frame = whole(one);
  return { column: column(shot, frame, knob.x ? 12 : frame.width - 12), knobColumn: column(shot, knob) };
};

/// Where a knob that points at marks begins and ends down its middle.
function pointedSpan(shot, { x, y, width, height }) {
  const inked = [...Array(2 * height + 4).keys()].map((at) => y - 1 + at / 2).filter((down) => shot.opacity({ x: x + width / 2, y: down }) > 0.5);
  return [inked[0], inked.at(-1) + 0.5];
}

const slider = (shot, one) => {
  if (one.variant === "vertical") return {};
  const [knob, trough] = [nodeOf(one, "slider"), nodeOf(one, "trough")];
  const marked = nodesOf(one, "indicator").length > 0;
  return {
    column: column(shot, trough, trough.width - 10),
    // A knob that points at marks is a shape in a larger node.
    ...(marked ? { pointed: shot.pair ? pointedSpan(shot, knob) : undefined } : { knobColumn: column(shot, knob) }),
  };
};

const segments = (shot, one) => ({ columns: nodesOf(one, "button").slice(0, 2).map((frame) => column(shot, frame, 20)) });
const trough = (shot, one) => ({ column: column(shot, nodeOf(one, "trough"), nodeOf(one, "trough").width - 10) });

const EXTRA = {
  button: boxed,
  "toggle-button": boxed,
  "icon-button": boxed,
  "menu-button": boxed,
  "drop-down-list": boxed,
  "color-button": (shot, one) => ({ ...boxed(shot, one), swatchColumn: column(shot, { x: 5, y: 5, width: one.geometry.frame.width - 10, height: one.geometry.frame.height - 10 }) }),
  "text-field": boxed,
  "password-field": boxed,
  "search-field": boxed,
  "number-field": boxed,
  calendar: (shot) => ({ line: shot.paint({ x: 100, y: 33.5 }) }),
  checkbox: choice("check"),
  "radio-button": choice("radio"),
  switch: toggle,
  slider,
  "segmented-control": segments,
  "progress-bar": trough,
  "title-bar": (shot, one) => ({ column: column(shot, whole(one), 30) }),
  menu: (shot, one) => ({ column: column(shot, nodeOf(one, "contents")) }),
  popover: (shot, one) => ({ column: column(shot, nodeOf(one, "contents")) }),
  "menu-bar": (shot) => ({ edge: shot.paint({ x: 150, y: 25.5 }) }),
  "message-bar": (shot, one) => ({ edge: shot.paint({ x: 200, y: one.geometry.frame.height - EDGE / 2 }) }),
  "navigation-sidebar": (shot) => ({ fill: shot.paint({ x: 80, y: 2 }) }),
  page: (shot) => ({ tabLine: shot.runs("y", 11, 25, 38).at(-1) }),
  scrollbar: (shot) => ({ trough: shot.paint({ x: 7, y: 150 }) }),
  table: (shot) => ({ headerLine: shot.paint({ x: 230, y: 24.5 }), columnLine: shot.paint({ x: 0.5, y: 5 }) }),
  tree: (shot, one) => nodesOf(one, "button").length === 0 ? {} : ({ headerLine: shot.paint({ x: 110, y: 24.5 }), columnLine: shot.paint({ x: nodeOf(one, "button").x + 0.5, y: 5 }) }),
  "text-area": (shot, one) => ({ low: shot.paint({ x: 100, y: one.geometry.frame.height - 2 }) }),
  "color-picker": (shot, one) => (nodesOf(one, "plane").length || nodesOf(one, "grid").length === 0 ? {} : { swatchLine: shot.paint({ x: 20, y: 0.5 }) }),
};

/// What GTK's own theme shows of a control besides what every theme is read for.
export const more = (shot, one) => EXTRA[one.kind]?.(shot, one) ?? {};
