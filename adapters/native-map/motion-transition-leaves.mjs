// What one Android Visibility transition (`fade`, `slide`, `explode`) does to each view it takes, as
// animator values and waits. The facts are those of the framework's public source: Fade, Slide,
// Explode, SidePropagation, CircularPropagation, VisibilityPropagation and
// Transition.createAnimators, https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/transition/
// Positions are in whole pixels there, so boxes in dp are put on the pixel grid of `density`.
import { gap } from "./motion-table.mjs";

/** How fast a propagation runs against the length of its transition (mPropagationSpeed). */
const SPEED = 3;

/** The modes of a Visibility transition: what it does to a view that comes in and to one that goes. */
const MODES = { fade_in: ["enter"], fade_out: ["exit"], fade_in_out: ["enter", "exit"], mode_in: ["enter"], mode_out: ["exit"] };

/** Java's Math.round, which rounds halves up. */
const javaRound = (value) => Math.floor(value + 0.5);

/** A box on the pixel grid: left, top, right and bottom. */
function pixelsOf([x, y, width, height], density) {
  const [left, top] = [javaRound(x * density), javaRound(y * density)];
  return [left, top, javaRound((x + width) * density), javaRound((y + height) * density)];
}

/** The centre of a view as VisibilityPropagation takes it: its place and half its size. */
const viewCenter = ([left, top, right, bottom]) => [left + Math.trunc((right - left) / 2), top + Math.trunc((bottom - top) / 2)];

/** The centre of an epicenter (Rect.centerX). */
const rectCenter = ([left, top, right, bottom]) => [(left + right) >> 1, (top + bottom) >> 1];

/** The edge that `start` and `end` name in the writing direction of the scene root. */
function sideOf(edge, rtl) {
  if (edge === "start") return rtl ? "right" : "left";
  if (edge === "end") return rtl ? "left" : "right";
  return edge;
}

/** SidePropagation: the wait of a view by how far it is from the edge, along it from the epicenter. */
function sideDelay(scene, view, leaf, sign) {
  const [left, top, right, bottom] = scene.root;
  const [x, y] = viewCenter(view.pixels);
  const [ex, ey] = scene.epicenter ? rectCenter(scene.epicenter) : [Math.trunc((left + right) / 2), Math.trunc((top + bottom) / 2)];
  const edge = leaf.arguments.slideEdge ?? "bottom";
  const distance = { left: right - x + Math.abs(ey - y), top: bottom - y + Math.abs(ex - x), right: x - left + Math.abs(ey - y), bottom: y - top + Math.abs(ex - x) }[sideOf(edge, scene.rtl)];
  const longest = ["left", "right", "start", "end"].includes(edge) ? right - left : bottom - top;
  const share = Math.fround(distance / longest);
  return javaRound(Math.fround(Math.fround((leaf.duration ?? 300) * sign / SPEED) * share));
}

/** CircularPropagation: the wait of a view by its distance from the epicenter. */
function circleDelay(scene, view, leaf, sign) {
  const [left, top, right, bottom] = scene.root;
  const [x, y] = viewCenter(view.pixels);
  const [ex, ey] = scene.epicenter ? rectCenter(scene.epicenter) : [left + Math.trunc((right - left) / 2), top + Math.trunc((bottom - top) / 2)];
  const share = Math.hypot(ex - x, ey - y) / Math.hypot(right - left, bottom - top);
  return javaRound(Math.fround(((leaf.duration ?? 300) * sign) / SPEED) * share);
}

const PROPAGATIONS = { slide: sideDelay, explode: circleDelay };

/** Where Explode sends a view: out from the epicenter, as far as the farthest corner of the root. */
function explodeOut(scene, view) {
  const [left, top, right, bottom] = scene.root;
  const [fx, fy] = scene.epicenter ? rectCenter(scene.epicenter) : [left + Math.trunc((right - left) / 2), top + Math.trunc((bottom - top) / 2)];
  const [x, y] = rectCenter(view.pixels);
  if (x === fx && y === fy) gap("Explode sends a view at the epicenter in a random direction (Math.random)", view.path.join("/"));
  const size = Math.hypot(x - fx, y - fy);
  const farthest = Math.hypot(Math.max(fx - left, right - left - (fx - left)), Math.max(fy - top, bottom - top - (fy - top)));
  return [javaRound((farthest * (x - fx)) / size), javaRound((farthest * (y - fy)) / size)];
}

/** Where Slide puts a view that is gone: a whole scene root beyond its place. */
function slideOut(scene, leaf) {
  const [width, height] = scene.size;
  return { left: [-width, 0], top: [0, -height], right: [width, 0], bottom: [0, height] }[sideOf(leaf.arguments.slideEdge ?? "bottom", scene.rtl)] ?? gap("The edge of the slide is not known", leaf.arguments.slideEdge);
}

/** The values of a view for a leaf: alpha for a fade, the translation for a slide or explode. */
function valuesOf(scene, view, leaf, phase) {
  if (leaf.type === "fade") {
    const shown = view.alpha ?? 1;
    return [{ input: "alpha", values: phase === "enter" ? { from: 0, to: shown } : { from: shown, to: 0 } }];
  }
  const away = leaf.type === "slide" ? slideOut(scene, leaf) : explodeOut(scene, view).map((value) => value / scene.density);
  return ["translationX", "translationY"].map((input, axis) => ({ input, unit: "dp", values: phase === "enter" ? { from: away[axis], to: 0 } : { from: 0, to: away[axis] } })).filter(({ values }) => values.from !== values.to);
}

/** The animators of a Visibility leaf for the views it takes, each with its wait from the start
 * of the leaf: its own start delay and the propagation, less the least propagation of all. The
 * values of a view are read when it is the one asked for: a view that Explode sends in a random
 * direction leaves the waits of the others as they are. */
export function leafAnimators(scene, leaf, views, phase) {
  const modes = MODES[leaf.arguments.fadingMode ?? leaf.arguments.transitionVisibilityMode] ?? ["enter", "exit"];
  const propagation = PROPAGATIONS[leaf.type];
  const density = propagation ? (scene.density ?? gap("The transition places views on the pixels of the screen, whose density is a fact of the device")) : 1;
  // In a change of scene some views come and others go in one transition: each has its own phase.
  const placed = views.map((view) => ({ ...view, phase: view.phase ?? phase, pixels: pixelsOf(view.box, density) })).filter((view) => modes.includes(view.phase));
  const waits = placed.map((view) => (propagation ? propagation(scene, view, leaf, view.phase === "enter" ? 1 : -1) : 0));
  const least = Math.min(...waits);
  const easing = (view) => leaf.interpolator ?? (leaf.type === "fade" ? undefined : view.phase === "enter" ? "decelerate_interpolator" : "accelerate_interpolator");
  return placed.map((view, at) => ({ view, delay: waits[at] - least + (leaf.startDelay ?? 0), duration: leaf.duration ?? 300, interpolator: easing(view), values: () => valuesOf(scene, view, leaf, view.phase) }));
}
