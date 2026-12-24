// The wait of each child of an Android view group that runs a layout animation (source model §9):
// the controller of the group (`layoutAnimation`, or `gridLayoutAnimation` for a grid) starts the
// animation of each child later by its place among the others. The facts are those of the
// framework's public source: LayoutAnimationController.getDelayForView and getTransformedIndex,
// GridLayoutAnimationController.getDelayForView and AnimationSet.getDuration,
// https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/view/animation/
// The arithmetic is Java's, in floats.
import { complexOf } from "./android-complex.mjs";
import { curveOf } from "./motion-curves.mjs";
import { valueOf } from "./motion-running.mjs";
import { gap, own } from "./motion-table.mjs";

const f = Math.fround;

/** A delay of the resource as Animation.Description reads it: a share (`50%`) through the
 * resource's complex value, or a plain number. */
function shareOf(value) {
  if (value === undefined) return 0;
  if (typeof value === "number") return f(value);
  const share = typeof value === "string" && value.match(/^(-?[\d.]+)%$/);
  return share ? f(complexOf(Number(share[1]), 0.01)) : gap("The delay of the layout animation is not known", value);
}

/** The output of an Android interpolator at a share of its input. */
function eased(easing, share) {
  if (!easing || easing.kind === "linear") return share;
  if (easing.kind === "halfCosine") return (1 - Math.cos(Math.PI * share)) / 2;
  if (easing.kind === "power") return share ** easing.exponent;
  if (easing.kind === "flipped") return 1 - eased(easing.easing, 1 - share);
  if (easing.kind === "cubicBezier") return valueOf(easing, share);
  if (easing.kind === "points") {
    const next = easing.points.findIndex(({ input }) => input >= share);
    if (next <= 0) return easing.points.at(next)?.output ?? share;
    const [one, other] = [easing.points[next - 1], easing.points[next]];
    return one.output + ((share - one.input) / (other.input - one.input)) * (other.output - one.output);
  }
  return gap("The interpolator of the layout animation's delays is not read", easing.kind);
}

/** How long the animation of a child runs, as its set says (AnimationSet.getDuration): its own
 * duration, or the longest of its children's. */
function durationOf({ type, arguments: given = {}, children = [] }) {
  if (given.duration !== undefined) return given.duration;
  return type === "set" ? Math.max(0, ...children.map(durationOf)) : 0;
}

/** A place after the order of the controller: the same, the other way, or a random one. */
function ordered(order, index, count) {
  if (order === undefined || order === "normal") return index;
  if (order === "reverse") return count - 1 - index;
  return gap(order === "random" ? "A layout animation in random order takes the places of Random" : "The order of the layout animation is not known", order);
}

/** The place of a child in a grid and the waits of the grid between them, by the priority of its
 * controller: columns and rows at once, or one after the other. */
function gridWait(given, place, duration) {
  const { column, row, columns, rows } = place;
  const flags = String(given.direction ?? "left_to_right|top_to_bottom").split("|");
  const across = ordered(given.animationOrder, column, columns);
  const down = ordered(given.animationOrder, row, rows);
  const x = flags.includes("right_to_left") ? columns - 1 - across : across;
  const y = flags.includes("bottom_to_top") ? rows - 1 - down : down;
  const [columnDelay, rowDelay] = [f(shareOf(given.columnDelay) * duration), f(shareOf(given.rowDelay) * duration)];
  const priority = given.directionPriority ?? "none";
  if (priority === "column") return { wait: Math.trunc(f(f(y * rowDelay) + f(f(x * rows) * rowDelay))), total: f(f(rows * rowDelay) + f(f(columns * rows) * rowDelay)) };
  if (priority === "row") return { wait: Math.trunc(f(f(x * columnDelay) + f(f(y * columns) * columnDelay))), total: f(f(columns * columnDelay) + f(f(rows * columns) * columnDelay)) };
  if (priority !== "none") gap("The direction priority of the grid is not known", priority);
  return { wait: Math.trunc(f(f(x * columnDelay) + f(y * rowDelay))), total: f(f(columns * columnDelay) + f(rows * rowDelay)) };
}

/** The place of a child among those of the group and the wait between two of them. */
function listWait(given, { index, count }, duration) {
  const delay = f(shareOf(given.delay) * duration);
  return { wait: Math.trunc(f(ordered(given.animationOrder, index, count) * delay)), total: f(delay * count) };
}

const CONTROLLERS = { layoutAnimation: listWait, gridLayoutAnimation: gridWait };

/** The wait of a child: its place, `{ index, count }` among the children of the group or
 * `{ column, row, columns, rows }` in a grid, through the controller's interpolator. */
export function layoutDelay(platform, controller, place, animation) {
  const { type, arguments: given = {} } = controller;
  const waits = own(CONTROLLERS, type) ?? gap("The controller of the layout animation is not known", type);
  const { wait, total } = waits(given, place ?? gap("The place of the child among the others is a fact of the layout"), durationOf(animation));
  // Java divides 0 by 0 to NaN there, which waits no time.
  if (!(total > 0)) return 0;
  const easing = given.interpolator === undefined ? undefined : curveOf(platform, given.interpolator);
  return Math.trunc(f(f(eased(easing, f(wait / total))) * total));
}
