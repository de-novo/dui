// Records what Compose shows once the application starts, snaps, stops or seeks a value, in
// fixtures/native-motion/compose-started.json: the Compose host's `StartedKt` samples each call
// every 16 ms, and each row has the facts that the adapter gives for that call. Opt-in, with the
// variables of compose-controls.mjs:
//
//   DUI_GRADLE=… JAVA_HOME=… node scripts/platforms/compose-started.mjs [STARTED.json]
//
// With STARTED.json, the rows are made again from that output of StartedKt.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import * as compose from "./compose-controls.mjs";
import { convertMotion } from "../../adapters/native-map/offline-styles.mts";

const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
const OUTPUT = path("fixtures/native-motion/compose-started.json");

const call = (type, given = {}) => ({ type, arguments: given });
const linear = call("tween", { durationMillis: 300, easing: "LinearEasing" });
const up = { from: 0, to: 100 };

/** How far Compose's flings may be off: it computes them in 32-bit floats. */
const FLOATS = 0.03;

/** How far a scroll position may be off: Compose keeps it in whole pixels. */
const WHOLE = 0.501;

/** How far a sum of changes may be off: the host adds up each frame's change in 32-bit floats. */
const SUMS = 0.002;

/** How far the difference of two places may be off: each is a whole pixel. */
const APART = 2 * WHOLE;

/** The offset of a shared element that the application handed `velocity` px/s along x: the place
 * of its run with the speed less that of the same run without it. */
const handed = (bounds) => ({ call: "SharedContentState.prepareTransitionWithInitialVelocity", velocity: 2000, frameMs: 16, framesLate: 1, minus: `SharedContentState.prepareTransitionWithInitialVelocity.${bounds}.still`, tolerance: APART });
const low = (to) => ({ from: 0, to });

/** A lazy list of items 50 tall in a view 400 tall, whose items sit in the middle of the view at
 * these places, on a screen of 16 ms frames at a density of 1. */
const snapping = (from, velocity) => ({
  call: "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior",
  values: { from },
  velocity,
  itemSize: 50,
  snapPoints: Array.from({ length: 100 }, (_, item) => item * 50 - 175).filter((point) => point >= 0),
  frameMs: 16,
  density: 1,
  framesLate: 1,
});

/** A pager of ten pages 400 wide in a view as wide, from the scroll place `from`, on a screen of
 * 16 ms frames at a density of 1, after a fling the application starts. */
const paging = (from, velocity, more = {}) => ({
  call: "PagerDefaults.flingBehavior",
  values: { from },
  velocity,
  pageSize: 400,
  pageCount: 10,
  bounds: [0, 3600],
  dragDelta: 0,
  frameMs: 16,
  density: 1,
  framesLate: 1,
  ...more,
});

/** A carousel of ten items 180 wide in a view 400 wide, from its first item, whose last two items
 * snap 180 and 220 into the view by their keylines, as the Compose host measured them
 * (`CarouselLayout.multiBrowse`). */
const CAROUSEL = { pageSize: 180, pageCount: 10, bounds: [0, 1580], snapPositions: [0, 0, 0, 0, 0, 0, 0, 0, 180, 220], dragDelta: 0, frameMs: 16, density: 1, framesLate: 1 };
/** The host sums what the fling scrolled in floats, and the pager shows whole pixels. */
const carousel = (behavior, velocity) => ({ call: `carousel.CarouselDefaults.${behavior}`, values: { from: 0 }, velocity, ...CAROUSEL, tolerance: WHOLE });

/** A box between anchors at 0, 200 and 400, on a screen of 16 ms frames at a density of 1. */
const anchoring = (call, values, velocity) => ({ call, values, velocity, anchors: [0, 200, 400], frameMs: 16, density: 1 });

/** The facts of each sampled call. A stop is given at the last frame that shows the running value:
 * `stop()` after a delay of 160 ms runs before the frame of 160 ms moves the value, and
 * `cancelAnimation()` runs in that frame, after it has moved the value. */
/** The facts of each sampled call. `framesLate` is how many frames Compose takes to find a change
 * of state before the transition starts, which is playback and not motion. */
export const CASES = {
  "Animatable.animateTo": { call: "Animatable.animateTo", values: up },
  "Animatable.animateTo.tween": {
    call: "Animatable.animateTo",
    values: up,
    arguments: { animationSpec: linear },
  },
  "Animatable.animateTo.velocity": { call: "Animatable.animateTo", values: up, velocity: 2000 },
  "Animatable.animateTo.back": { call: "Animatable.animateTo", values: up, velocity: -1500 },
  "Animatable.snapTo": { call: "Animatable.snapTo", values: { from: 0, to: 40 } },
  "Animatable.stop": {
    call: "Animatable.stop",
    running: { call: "Animatable.animateTo", values: up, arguments: { animationSpec: linear } },
    stopsAfterMs: 144,
  },
  "AnimationScope.cancelAnimation": {
    call: "AnimationScope.cancelAnimation",
    running: {
      call: "SuspendAnimationKt.animateTo",
      values: up,
      arguments: { animationSpec: linear },
    },
    stopsAfterMs: 160,
  },
  "SuspendAnimationKt.animate": { call: "SuspendAnimationKt.animate", values: up },
  "SuspendAnimationKt.animate.tween": {
    call: "SuspendAnimationKt.animate",
    values: up,
    arguments: { animationSpec: linear },
  },
  "SuspendAnimationKt.animateTo": { call: "SuspendAnimationKt.animateTo", values: up },
  "TransitionKt.updateTransition": {
    call: "TransitionKt.updateTransition",
    values: up,
    framesLate: 2,
  },
  "TransitionKt.rememberTransition": {
    call: "TransitionKt.rememberTransition",
    values: up,
    spec: linear,
    framesLate: 2,
  },
  "TransitionKt.createChildTransition": {
    call: "TransitionKt.createChildTransition",
    values: up,
    spec: linear,
    framesLate: 2,
  },
  "InfiniteTransitionKt.rememberInfiniteTransition": {
    call: "InfiniteTransitionKt.rememberInfiniteTransition",
    values: up,
    arguments: {
      animationSpec: call("infiniteRepeatable", {
        animation: call("tween", { durationMillis: 200, easing: "LinearEasing" }),
        repeatMode: "RepeatMode.Reverse",
      }),
    },
  },
  "SeekableTransitionState.seekTo": {
    call: "SeekableTransitionState.seekTo",
    values: up,
    spec: linear,
    arguments: { fraction: 0.4 },
  },
  "SeekableTransitionState.animateTo": {
    call: "SeekableTransitionState.animateTo",
    values: up,
    spec: linear,
    fraction: 0.4,
    arguments: { animationSpec: linear },
    framesLate: 1,
  },
  "SeekableTransitionState.animateTo.default": {
    call: "SeekableTransitionState.animateTo",
    values: up,
    spec: linear,
    fraction: 0.4,
    framesLate: 1,
  },
  "SeekableTransitionState.snapTo": { call: "SeekableTransitionState.snapTo", values: up },
  "DeferredTransitionState.animateTo": {
    call: "DeferredTransitionState.animateTo",
    values: up,
    spec: linear,
    startsAfterMs: 96,
    framesLate: 1,
  },
  "DeferredTargetAnimation.updateTarget": {
    call: "DeferredTargetAnimation.updateTarget",
    values: up,
    arguments: { animationSpec: linear },
    startsAfterMs: 32,
    framesLate: 1,
  },
  "ScrollableDefaults.flingBehavior": { call: "ScrollableDefaults.flingBehavior", values: { from: 0 }, velocity: 2000, tolerance: FLOATS },
  "TopAppBarDefaults.flingAnimationSpec": { call: "Animatable.animateDecay", values: { from: 0 }, velocity: -1500, arguments: { animationSpec: "TopAppBarDefaults.flingAnimationSpec" }, tolerance: FLOATS },
  "ScrollState.animateScrollTo": { call: "ScrollState.animateScrollTo", values: low(300), tolerance: WHOLE },
  "ScrollExtensionsKt.animateScrollBy": { call: "ScrollExtensionsKt.animateScrollBy", values: low(300), tolerance: SUMS },
  "LazyListState.animateScrollToItem": { call: "LazyListState.animateScrollToItem", values: low(200), inView: true, framesLate: 1, tolerance: WHOLE },
  "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior": snapping(0, 2000),
  "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior.slow": snapping(0, 300),
  "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior.back": snapping(2000, -3000),
  "PagerDefaults.flingBehavior": paging(0, 2000),
  "PagerDefaults.flingBehavior.back": paging(1200, -2000),
  "PagerDefaults.flingBehavior.slow": paging(120, 300),
  "PagerDefaults.flingBehavior.between": paging(120, 2000),
  "PagerDefaults.flingBehavior.betweenBack": paging(1040, -1500),
  "PagerDefaults.flingBehavior.far": paging(0, 8000, { arguments: { pagerSnapDistance: { type: "PagerSnapDistance.atMost", arguments: { pages: 3 } } } }),
  "AnchoredDraggableDefaults.flingBehavior": anchoring("AnchoredDraggableDefaults.flingBehavior", { from: 130 }, 1000),
  "AnchoredDraggableDefaults.flingBehavior.slow": anchoring("AnchoredDraggableDefaults.flingBehavior", { from: 80 }, 50),
  "AnchoredDraggableDefaults.flingBehavior.slowPast": anchoring("AnchoredDraggableDefaults.flingBehavior", { from: 130 }, 50),
  "AnchoredDraggableKt.animateToWithDecay": anchoring("AnchoredDraggableKt.animateToWithDecay", { from: 0, to: 200 }, 2000),
  "AnchoredDraggableKt.animateToWithDecay.short": anchoring("AnchoredDraggableKt.animateToWithDecay", { from: 0, to: 200 }, 300),
  "AnchoredDraggableKt.animateToWithDecay.back": anchoring("AnchoredDraggableKt.animateToWithDecay", { from: 0, to: 200 }, -500),
  "SharedContentState.prepareTransitionWithInitialVelocity.default.handed": handed("default"),
  "SharedContentState.prepareTransitionWithInitialVelocity.tween.handed": handed("tween"),
  "SharedContentState.prepareTransitionWithInitialVelocity.spring.handed": handed("spring"),
  "CarouselDefaults.singleAdvanceFlingBehavior": carousel("singleAdvanceFlingBehavior", 2000),
  "CarouselDefaults.singleAdvanceFlingBehavior.slow": carousel("singleAdvanceFlingBehavior", 300),
  "CarouselDefaults.multiBrowseFlingBehavior": carousel("multiBrowseFlingBehavior", 3000),
  "CarouselDefaults.noSnapFlingBehavior": { call: "carousel.CarouselDefaults.noSnapFlingBehavior", values: { from: 0 }, velocity: 2000, framesLate: 1, tolerance: FLOATS },
  "PagerState.animateScrollToPage": { call: "PagerState.animateScrollToPage", values: { from: 0, to: 1 }, pageSize: 400, visiblePages: 1, framesLate: 1, tolerance: WHOLE },
  "PagerState.animateScrollToPage.far": { call: "PagerState.animateScrollToPage", values: { from: 0, to: 5 }, pageSize: 400, visiblePages: 1, framesLate: 1, tolerance: WHOLE },
  "TransformableStateKt.animatePanBy": { call: "TransformableStateKt.animatePanBy", values: low(300), tolerance: SUMS },
  "TransformableStateKt.animateZoomBy": { call: "TransformableStateKt.animateZoomBy", values: { from: 1, to: 3 }, scale: 100 },
  "TransformableStateKt.animateRotateBy": { call: "TransformableStateKt.animateRotateBy", values: low(90) },
  "TransformableStateKt.animateBy.zoom": { call: "TransformableStateKt.animateBy", values: { from: 1, to: 2 }, together: [1, 300, 0, 45], scale: 100 },
  "TransformableStateKt.animateBy.pan": { call: "TransformableStateKt.animateBy", values: low(300), together: [1, 300, 0, 45], tolerance: SUMS },
  "TransformableStateKt.animateBy.turn": { call: "TransformableStateKt.animateBy", values: low(45), together: [1, 300, 0, 45] },
  "AnchoredDraggableKt.animateTo": { call: "AnchoredDraggableKt.animateTo", values: up },
  "AnchoredDraggableKt.animateTo.tween": {
    call: "AnchoredDraggableKt.animateTo",
    values: up,
    arguments: { animationSpec: linear },
  },
  "AnchoredDraggableKt.snapTo": { call: "AnchoredDraggableKt.snapTo", values: up },
  "DrawerState.animateTo": {
    call: "DrawerState.animateTo",
    values: { from: -400, to: 0 },
    arguments: { anim: linear },
    startsAfterMs: 16,
  },
  "DrawerState.snapTo": {
    call: "DrawerState.snapTo",
    values: { from: -400, to: 0 },
    startsAfterMs: 16,
  },
  "SearchBarState.animateToExpanded": {
    call: "SearchBarState.animateToExpanded",
    values: { from: 0, to: 1 },
    scale: 100,
  },
  "SearchBarState.animateToCollapsed": {
    call: "SearchBarState.animateToCollapsed",
    values: { from: 1, to: 0 },
    scale: 100,
  },
  "SearchBarState.snapTo": {
    call: "SearchBarState.snapTo",
    values: { from: 0, to: 0.4 },
    scale: 100,
  },
  "PullToRefreshState.animateToThreshold": {
    call: "pulltorefresh.PullToRefreshState.animateToThreshold",
    values: { from: 0, to: 1 },
    scale: 100,
  },
  "PullToRefreshState.animateToHidden": {
    call: "pulltorefresh.PullToRefreshState.animateToHidden",
    values: { from: 1, to: 0 },
    scale: 100,
  },
  "PullToRefreshState.snapTo": {
    call: "pulltorefresh.PullToRefreshState.snapTo",
    values: { from: 0, to: 0.5 },
    scale: 100,
  },
};

const FROM = {
  syntax: "call",
  text: "sample",
  location: { file: "a", line: 1, column: 1, start: 0, end: 6 },
};

function animationsOf(name, fact) {
  const { animations, unresolved } = convertMotion([{ from: FROM, platform: "Compose", ...fact }], {
    target: "card",
  });
  if (unresolved.length) throw new Error(`${name}: ${unresolved[0].reason}`);
  return animations;
}

/** The place of the card at each time of the model: the sample that Compose shows once it has
 * found the change. */
const placesOf = (samples, framesLate, scale, stepMs) =>
  samples
    .slice(framesLate)
    .map((value, step) => [step * stepMs, { matrix: [1, 0, 0, 1, value / scale, 0] }]);

function measure() {
  const out = path("target/compose-host/started.json");
  execFileSync(join(process.env.JAVA_HOME, "bin/java"), [
    "-cp",
    compose.build(compose.gradle()),
    "StartedKt",
    out,
  ]);
  return JSON.parse(readFileSync(out, "utf8"));
}

/** The samples of a call, less those of the call `minus` names. */
function samplesOf(calls, name, minus) {
  if (!calls[name] || (minus && !calls[minus])) throw new Error(`the host did not sample ${name}`);
  return minus ? calls[name].map((value, index) => value - calls[minus][index]) : calls[name];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  // A file that StartedKt wrote elsewhere stands for a run of the host.
  const { stepMs, calls } = process.argv[2] ? JSON.parse(readFileSync(process.argv[2], "utf8")) : measure();
  const rows = Object.entries(CASES).map(([name, { framesLate = 0, scale = 1, tolerance, minus, ...fact }]) => {
    const facts = [{ motion: "started", input: "translationX", unit: "px", ...fact }];
    const samples = samplesOf(calls, name, minus);
    return {
      name,
      platform: "Compose",
      facts,
      framesLate,
      scale,
      ...(tolerance ? { tolerance } : {}),
      animations: animationsOf(name, facts[0]),
      at: placesOf(samples, framesLate, scale, stepMs),
    };
  });
  const lines = rows.map((row) => "    " + JSON.stringify(row));
  const source = `${compose.source()}, StartedKt`;
  writeFileSync(
    OUTPUT,
    `{\n  "source": ${JSON.stringify(source)},\n  "stepMs": ${stepMs},\n  "rows": [\n${lines.join(",\n")}\n  ]\n}\n`,
  );
}
