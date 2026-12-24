// The content transitions of an Android window or fragment (source model §9): the theme or the
// fragment names a transition resource for each side of a navigation, such as
// `windowEnterTransition`, and the framework runs it on the views of the window, each visible view
// or group that moves as one, from the scene root. The facts are those of the framework's public
// source: Window and PhoneWindow (the defaults), ActivityTransitionCoordinator,
// EnterTransitionCoordinator and ExitTransitionCoordinator (targets, overlaps and the background),
// FragmentTransition, TransitionSet and TransitionInflater,
// https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/
// The themes and transition resources of the platform are in rules/input/android-windows.v1.json.
import { readFileSync } from "node:fs";
import { leafAnimators } from "./motion-transition-leaves.mjs";
import { isTarget, targetsOf, transitioningViews } from "./motion-transition-views.mjs";
import { gap, own } from "./motion-table.mjs";
import { sixDecimals } from "./rounding.mjs";

const WINDOWS = JSON.parse(readFileSync(new URL("../../rules/input/android-windows.v1.json", import.meta.url), "utf8"));

/** A side without its own transition takes that of the other way (USE_DEFAULT_TRANSITION). */
const DEFAULTS = { windowReturnTransition: "windowEnterTransition", windowReenterTransition: "windowExitTransition", fragmentReturnTransition: "fragmentEnterTransition", fragmentReenterTransition: "fragmentExitTransition" };

/** Whether the views of a side come in or go. */
const PHASES = { Enter: "enter", Reenter: "enter", Exit: "exit", Return: "exit" };

/** The side that may wait for the other one to go, and the flag that lets it start at once. */
const OVERLAPS = { windowEnterTransition: "windowAllowEnterTransitionOverlap", windowReenterTransition: "windowAllowReturnTransitionOverlap", fragmentEnterTransition: "fragmentAllowEnterTransitionOverlap", fragmentReenterTransition: "fragmentAllowReturnTransitionOverlap" };

/** The transitions that move views by visibility; the others change what stays, which the views of
 * a side do not. */
const VISIBILITY = ["fade", "slide", "explode"];
const UNCHANGED = ["changeTransform", "changeClipBounds", "changeImageTransform", "changeScroll"];

/** A path motion moves a view along a curve, which the moves here do not read. */
function straight(node) {
  const curve = node.children.find(({ type }) => /pathMotion|arcMotion/i.test(type));
  if (curve) gap("A path motion moves the view along a curve", curve.type);
}

/** AutoTransition: what goes fades out, what stays moves, then what comes fades in. */
const AUTO = { type: "transitionSet", arguments: { transitionOrdering: "sequential" }, children: [{ type: "fade", arguments: { fadingMode: "fade_out" } }, { type: "changeBounds", arguments: {} }, { type: "fade", arguments: { fadingMode: "fade_in" } }] };

/** The items of the theme of the window with those the application sets, or those of a fragment. */
export function itemsOf(fact) {
  if (fact.attribute.startsWith("fragment")) return fact.items ?? {};
  const theme = fact.theme === undefined ? {} : (own(WINDOWS.themes, fact.theme) ?? gap("The theme is a fact of the application", fact.theme));
  if (fact.theme === undefined && fact.items === undefined) gap("The theme of the window is a fact of the application");
  return { ...theme, ...fact.items };
}

/** The transition resource of a side, with the default of the other way; none for @null. */
export function resourceOf(fact, items, attribute, defaults = DEFAULTS) {
  const name = own(items, attribute);
  if (name === undefined && own(defaults, attribute)) return resourceOf(fact, items, defaults[attribute], defaults);
  if (name === undefined || name === "@null") return undefined;
  return fact.transitions?.[name] ?? own(WINDOWS.transitions, name) ?? gap("The transition resource is a fact of the application", name);
}

/** A transition element with what its sets give it: their duration and interpolator. */
export function inherited(node, from = {}) {
  if (node.type === "autoTransition") return inherited({ ...AUTO, arguments: { ...node.arguments, ...AUTO.arguments }, children: [...AUTO.children, ...(node.children ?? [])] }, from);
  const given = node.arguments ?? {};
  const duration = from.duration ?? (given.duration >= 0 ? given.duration : undefined);
  const interpolator = from.interpolator ?? given.interpolator;
  const children = (node.children ?? []).filter(({ type }) => type !== "targets").map((child) => inherited(child, { duration: node.type === "transitionSet" ? duration : undefined, interpolator: node.type === "transitionSet" ? interpolator : undefined }));
  return { ...node, arguments: given, duration, interpolator, children, targets: targetsOf(node) };
}

/** ChangeBounds moves the views whose box the change of scene moves, all at once (`moved`); the
 * views of a navigation side keep theirs. */
function boundsAnimators(node, views, at, wait) {
  straight(node);
  const animators = views.filter(({ moved }) => moved).map((view) => ({ view, bounds: true, delay: at + wait, duration: node.duration ?? 300, interpolator: node.interpolator }));
  return { animators, end: animators.length ? at + wait + Math.max(...animators.map(({ duration }) => duration)) : at };
}

/** ChangeTransform moves a view whose parent changed (`reparented`) from where the old parent
 * put it on the screen, in the scene root's overlay unless `reparentWithOverlay` is false. Only
 * where the two parents lie apart does that move it. */
function reparentAnimators(node, views, at, wait) {
  if (node.arguments.reparent === false) return { animators: [], end: at };
  straight(node);
  const overlay = node.arguments.reparentWithOverlay !== false;
  const animators = views.filter(({ reparented, parentMoves }) => reparented && parentMoves).map((view) => ({ view, reparent: true, overlay, delay: at + wait, duration: node.duration ?? 300, interpolator: node.interpolator }));
  return { animators, end: animators.length ? at + wait + Math.max(...animators.map(({ duration }) => duration)) : at };
}

/** When the next child of a sequential set runs: at once after one that had nothing to animate,
 * else with the frame after the one its last animator ended on, on the frames of `refreshRate`. */
function nextRun(ran, context) {
  if (!ran.animators.length) return ran.end;
  const rate = context.refreshRate ?? gap("A set runs its next transition on the frame after the last one ended, and the frames are those of the device's refresh rate");
  // The end may carry the rounding of an earlier frame, which is no frame of its own.
  return sixDecimals((Math.ceil((ran.end * rate) / 1000 - 1e-5) + 1) * (1000 / rate));
}

/** The animators of a transition that runs at `at` with the start delay `delay` from its sets, and
 * when it ends: a set plays its children together or one after the other (TransitionSet). */
export function schedule(node, views, context, at, delay) {
  const taken = views.filter((view) => isTarget(node.targets, view));
  const wait = delay + Math.max(node.arguments.startDelay ?? 0, 0);
  if (node.type === "transitionSet") {
    const sequential = node.arguments.transitionOrdering === "sequential";
    let [end, animators] = [at, []];
    let next = at;
    node.children.forEach((child, place) => {
      const ran = schedule(child, taken, context, sequential ? next : at, sequential && place > 0 ? 0 : wait);
      animators = [...animators, ...ran.animators];
      end = sequential ? ran.end : Math.max(end, ran.end);
      if (sequential && place < node.children.length - 1) next = nextRun(ran, context);
    });
    return { animators, end };
  }
  if (node.type === "changeBounds") return boundsAnimators(node, taken, at, wait);
  if (UNCHANGED.includes(node.type)) {
    if (taken.some(({ differs = [] }) => differs.includes(node.type))) gap("The views of the two scenes differ in what this transition changes", node.type);
    if (node.type === "changeTransform") return reparentAnimators(node, taken, at, wait);
    return { animators: [], end: at };
  }
  // A transition of its own class that the caller knows, such as the reveal of a popup.
  const custom = node.type === "transition" && context.leaves?.[node.class];
  if (custom) return custom({ ...node, startDelay: wait }, taken, at);
  if (!VISIBILITY.includes(node.type)) gap(node.type === "transition" ? "A transition of its own class is code that the resource names" : "The transition is not known", node.class ?? node.type);
  const animators = leafAnimators(context.scene, { ...node, startDelay: wait }, taken.filter(({ moved, stays }) => !moved && !stays), context.phase).map((animator) => ({ ...animator, delay: at + animator.delay }));
  return { animators, end: animators.length ? Math.max(...animators.map(({ delay: start, duration }) => start + duration)) : at };
}

/** The scene of a side: its root on the pixel grid and in dp, its writing direction and epicenter. */
export function sceneOf(fact) {
  const root = fact.root ?? (fact.attribute.startsWith("fragment") ? gap("A fragment's transition runs in its container, whose box is a fact of the layout") : [0, 0, ...(fact.window ?? gap("The window size is a fact of the device"))]);
  const grid = (box) => box.map((value, at) => Math.floor((at < 2 ? value : value + box[at - 2]) * (fact.density ?? 1) + 0.5));
  return { root: grid(root), size: root.slice(2), density: fact.density, rtl: fact.direction === "rtl", epicenter: fact.epicenter && grid(fact.epicenter) };
}

/** When the views of a side start: at once, or once the other side has gone where the flag says
 * that they wait. */
function waitOf(fact, items) {
  const flag = own(OVERLAPS, fact.attribute);
  if (!flag || own(items, flag) !== false) return 0;
  return fact.waitsMs ?? gap("The views wait until those of the other window have gone, which is the length of that window's transition", flag);
}

/** The side, its phase and items, and whether the window lets activity transitions run at all. */
function sideOf(fact) {
  const attribute = fact.attribute ?? gap("The navigation names the transition attribute it reads");
  const way = attribute.match(/^(window|fragment)(Enter|Exit|Return|Reenter)Transition$/) ?? gap("The attribute is not one of a side of a navigation", attribute);
  const items = itemsOf(fact);
  return { phase: PHASES[way[2]], items, runs: way[1] === "fragment" || own(items, "windowActivityTransitions") === true };
}

/** The window background behind the views: it fades in while the window comes the first time,
 * over `windowTransitionBackgroundFadeDuration`. */
function backgroundFacts(fact, items, wait) {
  if (fact.attribute === "windowReturnTransition") gap("The background fades out once the system has made the window translucent, at a time that the application does not set");
  if (fact.attribute !== "windowEnterTransition") return [];
  const duration = own(items, "windowTransitionBackgroundFadeDuration") ?? 300;
  return [{ input: "alpha", values: { from: 0, to: 1 }, delay: wait, duration }];
}

/** The animate facts of the element for a side of a navigation. */
function sideFacts(fact) {
  const { phase, items, runs } = sideOf(fact);
  if (!runs) return [];
  const wait = waitOf(fact, items);
  if (fact.part === "background") return backgroundFacts(fact, items, wait);
  const resource = resourceOf(fact, items, fact.attribute);
  if (!resource) return [];
  const scene = sceneOf(fact);
  const views = transitioningViews(fact.views ?? gap("The transition reads the views of the window"), fact.root ?? [0, 0, ...scene.size]);
  const node = (fact.node ?? gap("The element's place among the views is a fact of the layout")).join("/");
  const { animators } = schedule(inherited(resource), views, { scene, phase, refreshRate: fact.refreshRate }, 0, 0);
  return animators.filter(({ view }) => view.path.join("/") === node).flatMap(({ delay, duration, interpolator, values }) => values().map((one) => ({ ...one, delay: delay + wait, duration, interpolator })));
}

/** How long the views of a side take, for the side that waits for it. */
export function transitionLength(fact) {
  const { phase, items, runs } = sideOf(fact);
  const resource = runs && resourceOf(fact, items, fact.attribute);
  if (!resource) return 0;
  const scene = sceneOf(fact);
  return schedule(inherited(resource), transitioningViews(fact.views ?? [], fact.root ?? [0, 0, ...scene.size]), { scene, phase, refreshRate: fact.refreshRate }, 0, 0).end;
}

/** The animations of the element for a side of a navigation; `animate` converts each animator.
 * The transition puts the view at its first value at once and holds it while the view waits
 * (Fade.createAnimation, TranslationAnimationCreator), and so does the window for its background. */
export function windowTransitionMotion(fact, { animate }) {
  const trigger = { kind: "presence", phase: sideOf(fact).phase };
  return sideFacts(fact).flatMap(({ input, values, unit, delay, duration, interpolator }) => {
    const times = { duration, startOffset: delay, ...(interpolator ? { interpolator } : {}) };
    return animate({ platform: fact.platform, from: fact.from, motion: "animate", input, values, ...(unit ? { unit } : {}), spec: { type: "objectAnimator", arguments: times } });
  }).map((animation) => ({ ...animation, trigger, timing: { ...animation.timing, fill: "both" } }));
}
