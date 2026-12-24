// The transitions of an Android popup window (source model §9): the popup's style names a
// transition resource for when it comes (`popupEnterTransition`) and goes (`popupExitTransition`),
// and the popup's decor runs it on its child, the popup's background, with the anchor as the
// epicenter. The platform's popups reveal themselves from the anchor (EpicenterTranslateClipReveal)
// while they fade in. The facts are those of the framework's public source: PopupWindow
// (getTransition, getTransitionEpicenter, PopupDecorView.startEnterTransition and
// startExitTransition) and com.android.internal.transition.EpicenterTranslateClipReveal,
// https://android.googlesource.com/platform/frameworks/base/+/main/core/java/
// The platform's popup styles are in rules/input/android-windows.v1.json.
import { readFileSync } from "node:fs";
import { curveOf } from "./motion-curves.mjs";
import { eased } from "./motion-layout-delays.mjs";
import { inherited, resourceOf, schedule } from "./motion-window-transitions.mjs";
import { gap, own } from "./motion-table.mjs";
import { sixDecimals } from "./rounding.mjs";

const WINDOWS = JSON.parse(readFileSync(new URL("../../rules/input/android-windows.v1.json", import.meta.url), "utf8"));
const REVEAL = "com.android.internal.transition.EpicenterTranslateClipReveal";

/** A popup without an exit transition of its own goes by a copy of the one it came with. */
const DEFAULTS = { popupExitTransition: "popupEnterTransition" };
const PHASES = { popupEnterTransition: "enter", popupExitTransition: "exit" };

/** The interpolators of each axis of the reveal when the resource names none (TransitionConstants). */
const AXES = { interpolatorX: "linear_out_slow_in", interpolatorY: "fast_out_slow_in", interpolatorZ: "fast_out_slow_in" };

const f = Math.fround;
const javaRound = (value) => Math.floor(value + 0.5);
/** Rect.centerX and centerY. */
const centerOf = ([left, top, right, bottom]) => [(left + right) >> 1, (top + bottom) >> 1];

/** The items of the popup's style: those the application gives, or those of the platform's style
 * that the theme names for this kind of popup, such as `listPopupWindowStyle`. */
function itemsOf(fact) {
  if (fact.items) return fact.items;
  const theme = own(WINDOWS.popups, fact.theme ?? gap("The theme of the popup is a fact of the application")) ?? gap("The theme is a fact of the application", fact.theme);
  return own(theme, fact.popupStyle ?? gap("The kind of popup names the style attribute of the theme it takes", "popupStyle")) ?? gap("The theme names no such popup style", fact.popupStyle);
}

/** The state of one axis as EpicenterTranslateClipReveal keeps it: the clip's two edges where the
 * view's translation puts them, and the translation. */
const state = (lower, upper, trans) => ({ lower, upper, trans });

/** StateEvaluator: each part moves by a whole number of pixels. */
function between(start, end, share) {
  const step = (one, other) => one + Math.trunc(f((other - one) * share));
  return state(step(start.lower, end.lower), step(start.upper, end.upper), f(start.trans + Math.trunc(f((end.trans - start.trans) * share))));
}

/** The two states of each axis and the translation in depth, for a view that comes or goes. */
function endsOf(bounds, epicenter, z, phase) {
  const [bx, by] = centerOf(bounds);
  const [ex, ey] = centerOf(epicenter);
  const shown = { x: state(bounds[0], bounds[2], 0), y: state(bounds[1], bounds[3], 0), z: 0 };
  const hidden = { x: state(epicenter[0], epicenter[2], ex - bx), y: state(epicenter[1], epicenter[3], ey - by), z: -z };
  return phase === "enter" ? [hidden, shown] : [shown, hidden];
}

/** What the reveal shows on one frame: the translation, the clip and the height, in dp. */
function frameOf(ends, easings, share, density) {
  const [x, y] = ["x", "y"].map((axis) => between(ends[0][axis], ends[1][axis], f(eased(easings[axis], share))));
  const z = ends[0].z + (ends[1].z - ends[0].z) * eased(easings.z, share);
  const clip = [x.lower - Math.trunc(x.trans), y.lower - Math.trunc(y.trans), x.upper - Math.trunc(x.trans), y.upper - Math.trunc(y.trans)];
  return { x: x.trans / density, y: y.trans / density, z: z / density, clip: clip.map((edge) => edge / density) };
}

const dp = (value) => ({ value: sixDecimals(value), unit: "dp" });

/** The keyframes of the reveal: the values of each frame of the device, which the platform draws
 * and holds until the next one. */
function revealTracks(leaf, scene, phase) {
  const { bounds, epicenter, z, density, refreshRate, elevation } = scene;
  const easings = Object.fromEntries(Object.entries(AXES).map(([name, fallback]) => [name.slice(-1).toLowerCase(), curveOf("Android", leaf.arguments[name] ?? fallback)]));
  const ends = endsOf(bounds, epicenter, z, phase);
  const duration = leaf.duration ?? 300;
  const rate = refreshRate ?? gap("The reveal moves by whole pixels on each frame, and the frames are those of the device's refresh rate");
  const count = Math.ceil((duration * rate) / 1000);
  const frames = Array.from({ length: count + 1 }, (_, at) => Math.min((at * 1000) / rate / duration, 1)).map((share) => ({ share, ...frameOf(ends, easings, share, density) }));
  const keyframes = (value) => frames.map((frame) => ({ offset: sixDecimals(frame.share), value: value(frame) }));
  const translate = ({ x, y }) => ({ kind: "transforms", operations: [{ translate: { x: dp(x), y: dp(y) } }] });
  const clip = ({ clip: [left, top, right, bottom] }) => ({ kind: "clipShape", clips: [{ shape: { xywh: { x: dp(left), y: dp(top), width: dp(right - left), height: dp(bottom - top) } } }] });
  return [
    { property: "transform", part: "translate", keyframes: keyframes(translate).map((frame) => ({ ...frame, composition: "accumulate" })) },
    { property: "clipShape", keyframes: keyframes(clip) },
    { property: "elevation", keyframes: keyframes(({ z: raised }) => ({ kind: "length", ...dp(elevation + raised) })) },
  ];
}

/** The scene of the popup: its background on the pixel grid, the epicenter and the height. */
function sceneOf(fact, items) {
  const density = fact.density ?? gap("The reveal places the popup on the pixels of the screen, whose density is a fact of the device");
  const [width, height] = fact.size ?? gap("The size of the popup's background is a fact of the layout");
  const bounds = [0, 0, javaRound(width * density), javaRound(height * density)];
  if (!("epicenter" in fact)) gap("The popup's anchor, relative to the popup, is a fact of the layout; a popup shown at a place without one has `epicenter: null`");
  const [cx, cy] = centerOf(bounds);
  const grid = ([x, y, w, h]) => [javaRound(x * density), javaRound(y * density), javaRound((x + w) * density), javaRound((y + h) * density)];
  const epicenter = fact.epicenter ? grid(fact.epicenter) : [cx, cy, cx, cy];
  const elevation = fact.elevation ?? items.popupElevation ?? 0;
  return { bounds, epicenter, density, elevation, z: f(elevation * density), refreshRate: fact.refreshRate, root: bounds, size: [width, height] };
}

/** The animations of the popup's background as it comes or goes; `animate` converts a fade. */
export function popupTransitionMotion(fact, { animate }) {
  const attribute = fact.attribute ?? gap("The popup names the transition attribute it reads");
  const phase = own(PHASES, attribute) ?? gap("The attribute is not a popup transition", attribute);
  const items = itemsOf(fact);
  const resource = resourceOf(fact, items, attribute, DEFAULTS);
  if (!resource) return [];
  const scene = sceneOf(fact, items);
  const reveal = (leaf, views, at) => ({ animators: views.map((view) => ({ view, delay: at + (leaf.startDelay ?? 0), duration: leaf.duration ?? 300, tracks: () => revealTracks(leaf, scene, phase) })), end: at + (leaf.startDelay ?? 0) + (leaf.duration ?? 300) });
  const view = { box: [0, 0, ...scene.size], path: [0], phase };
  const { animators } = schedule(inherited(resource), [view], { scene, phase, refreshRate: fact.refreshRate, leaves: { [REVEAL]: reveal } }, 0, 0);
  const trigger = { kind: "presence", phase };
  return animators.flatMap(({ delay, duration, interpolator, values, tracks }) => {
    if (tracks) return [{ trigger, timing: { durationMs: duration, ...(delay ? { delayMs: delay } : {}), fill: "both" }, tracks: tracks() }];
    const times = { duration, startOffset: delay, ...(interpolator ? { interpolator } : {}) };
    return values().flatMap(({ input, values: given }) => animate({ platform: fact.platform, from: fact.from, motion: "animate", input, values: given, spec: { type: "objectAnimator", arguments: times } }));
  }).map((animation) => ({ ...animation, trigger, timing: { ...animation.timing, fill: "both" } }));
}
