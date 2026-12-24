// Motion facts of one native element as animations of the model (source model §9).
//
// A fact has `platform`, `from`, where the platform tells the way back from the way there
// `backwards`, and one `motion`:
// - `change`: values of `inputs`, or the `box` (`position`, `size` or `both`), move by
//   `spec` when the application changes them; the box may take a `path`;
// - `animate`: `input` runs through `values` (`from`, `by`, `to`) or the keyframes of `spec`; one
//   that takes over from an animation under way has what is `shown` then (motion-takeover.mjs), and
//   one of a layer may be `removedAfter` some seconds;
// - `phases`: `input` goes through `phases` with one of `animations` on the way to each, without end or
//   `once` (motion-phases.mjs);
// - `group`: several `animations`, each an `animate` fact, run by the clock of `spec`;
// - `transition`: `transition` says how the element appears and goes away; a piece of `glass` has
//   the other pieces around it (motion-glass.mjs), and a text whose `glyphs` change has those of
//   both texts (motion-glyphs.mjs);
// - `widget`: a widget of the platform animates its content by itself;
// - `shared`: the element comes from the box of `matched` on another screen, and `cutBy` is the
//   nearest shared element around it with a cut of its own;
// - `effect`: a view animation resource, such as `<alpha>` in a `<set>`; on a child of a group
//   with a `layoutAnimation`, it waits by the child's `place` (motion-layout-delays.mjs);
// - `scroll`: `input` has one of the `values` by the place of the element in its scroll view;
// - `scrollTo`: the content of a scroll view moves to a `target` in it, or gets another size
//   (motion-scroll-places.mjs);
// - `started`: the application starts, snaps, stops or seeks a value with `call`, and the facts
//   around it give the values on both sides (motion-started.mjs);
// - `pictures`: a sequence of `pictures` takes the place of the element's own, or of its background
//   with `asBackground` (motion-pictures.mjs);
// - `symbol`: an `effect` of Apple's symbols (motion-symbols.mjs);
// - `animatedVector`: the animators of an Android animated vector run on the nodes of its vector
//   (motion-vectors.mjs), and `animatedSelector`: an Android animated selector runs the transition
//   between the items its view changes between (motion-selectors.mjs);
// - `route`: the page of a Flutter page route that is pushed, or the page below it, moves by the
//   transition its route and theme choose (motion-routes.mjs);
// - `bodies`: physics move the element among other items (motion-bodies.mjs);
// - `navigation`: an Android window or fragment comes or goes by its window animation style
//   (motion-navigation.mjs), `navigationBackdrop`: the screen under the windows of a navigation
//   (motion-backdrops.mjs), `windowMove`: a shown window whose frame moves (motion-window-moves.mjs),
//   and `windowTransition`: its views do by the transition of a side of
//   the navigation (motion-window-transitions.mjs);
// - `sceneTransition`: the views of an Android scene root change to those of another scene
//   (motion-scene-transitions.mjs), and `popupTransition`: an Android popup comes or goes by the
//   transition of its style (motion-popup-transitions.mjs).
// `given` has the values that the source reads from the running application (motion-given.mjs).
import { argumentsOf, gap, isRecord, MotionGap, motionTable, numberOf, own, ruleOf } from "./motion-table.mjs";
import { bodyMotion } from "./motion-bodies.mjs";
import { withFadeCuts } from "./layer-cuts.mjs";
import { removedAfter, withGiven } from "./motion-given.mjs";
import { grouped, madeInput, piledUp } from "./motion-layers.mjs";
import { smoothFrames } from "./motion-splines.mjs";
import { levelMotion } from "./motion-level.mjs";
import { markMotion } from "./motion-marks.mjs";
import { extendTracks } from "./motion-extend.mjs";
import { bent, boxChange, changedBox, heldMotion, isShared, raisedMotion, sharedElement } from "./motion-shared.mjs";
import { bounceMotion } from "./motion-bounce.mjs";
import { overscrollMotion } from "./motion-overscroll.mjs";
import { flyingBarMotion } from "./motion-flying-bars.mjs";
import { pulledBarMotion } from "./motion-pulled-bar.mjs";
import { alongPath } from "./motion-ways.mjs";
import { pictureMotion, progressMotion } from "./motion-pictures.mjs";
import { selectorMotion } from "./motion-selectors.mjs";
import { routeMotion } from "./motion-routes.mjs";
import { vectorMotion } from "./motion-vectors.mjs";
import { phaseMotion } from "./motion-phases.mjs";
import { scrolled } from "./motion-scrolls.mjs";
import { scrollToMotion } from "./motion-scroll-places.mjs";
import { startedMotion } from "./motion-started.mjs";
import { framesAlong } from "./motion-along.mjs";
import { builtEffects } from "./motion-builders.mjs";
import { marqueeMotion } from "./motion-marquee.mjs";
import { sparkleMotion } from "./motion-sparkles.mjs";
import { splashMotion } from "./motion-splashes.mjs";
import { isSimulation, simulated } from "./motion-simulations.mjs";
import { changeTiming, timingOf } from "./motion-timing.mjs";
import { complexOf } from "./android-complex.mjs";
import { navigationMotion } from "./motion-navigation.mjs";
import { backdropMotion } from "./motion-backdrops.mjs";
import { windowMoveMotion } from "./motion-window-moves.mjs";
import { layoutDelay } from "./motion-layout-delays.mjs";
import { windowTransitionMotion } from "./motion-window-transitions.mjs";
import { popupTransitionMotion } from "./motion-popup-transitions.mjs";
import { sharedTransitionMotion } from "./motion-shared-transitions.mjs";
import { sceneMotion } from "./motion-scene-transitions.mjs";
import { symbolMotion } from "./motion-symbols.mjs";
import { takenOver } from "./motion-takeover.mjs";
import { changedProperties, partTrack, tracksOf } from "./motion-tracks.mjs";
import { rotateTracks, scaleTracks, transitionEffects } from "./motion-transitions.mjs";

/** The timing of an effect that is not inside a repetition holds its ends, unless the spec
 * says otherwise. */
function held(platform, timing) {
  const { fill = motionTable(platform).fill, ...rest } = timing;
  return fill && fill !== "none" ? { ...rest, fill } : rest;
}

const presence = (phase) => ({ kind: "presence", phase });

function endpoints(values, frames = []) {
  const inner = frames.filter(({ offset, value }) => value !== undefined || (offset > 0 && offset < 1));
  const has = (offset) => inner.some((frame) => frame.offset === offset);
  const start = frames.find((frame) => frame.offset === 0 && frame.value === undefined);
  return [
    ...(has(0) ? [] : [{ offset: 0, value: values?.from, ...(start?.easing ? { easing: start.easing } : {}) }]),
    ...inner,
    ...(has(1) ? [] : [{ offset: 1, value: values?.to }]),
  ];
}

function change({ platform, inputs = [], box, path, spec, backwards }, options = {}) {
  const { timing, frames, path: along } = changeTiming(platform, spec, backwards);
  if (along && inputs.length) gap("curvedPath");
  if (frames) gap("Keyframes with values of their own need the input they are for");
  const tracks = changedProperties(platform, inputs).map((property) => ({ property }));
  const moved = { trigger: { kind: "change" }, timing: held(platform, timing) };
  return [...(tracks.length ? [{ ...moved, tracks }] : []), ...(box ? [{ ...moved, ...bent(platform, changedBox(platform, box), { timing: moved.timing, path: along }, path, options) }] : [])];
}

// Core Animation can name the distance instead of one of the ends.
function ends({ from, by, to } = {}) {
  if (by === undefined) return { from, to };
  if (from !== undefined) return { from, to: from + by };
  if (to !== undefined) return { from: to - by, to };
  return gap("The distance starts from a value that only the running application has");
}

/** The properties that take the first and the second coordinate of a path as it is followed. */
function follow(fact, options) {
  const { timing, frames } = timingOf(fact.platform, fact.spec);
  if (frames) gap("A path of values has no keyframes of its own");
  const along = framesAlong(options.segments(fact.pathData));
  const tracks = (fact.inputs ?? []).flatMap((input, axis) =>
    input ? tracksOf({ ...fact, input }, along.map(({ offset, value }) => ({ offset, value: value[axis] })), options) : [],
  );
  if (!tracks.length) gap("The properties that follow the path are not known");
  return [{ trigger: fact.trigger, timing: held(fact.platform, timing), tracks }];
}

function animate(fact, options) {
  if (fact.pathData !== undefined) return follow(fact, options);
  const { timing, tracks } = animated(fact, options);
  const animation = { trigger: fact.trigger, timing: held(fact.platform, timing), tracks };
  return fact.removedAfter === undefined ? [animation] : removedAfter(animation, fact.removedAfter);
}

/** The layer goes along the path of its spec. */
function followed(fact, { timing, along: { path, ...how }, additive }, options) {
  if (!ruleOf(fact.platform, "properties", fact.input)?.placed) gap("curvedPath");
  const ways = alongPath({ segments: typeof path === "string" ? options.segments(path) : path, ...how });
  const { degrees, ...axes } = ways;
  const tracks = Object.entries(axes).flatMap(([axis, frames]) => tracksOf({ ...fact, input: `position.${axis}` }, frames, { ...options, additive }));
  return { timing, tracks: [...tracks, ...(degrees ? [partTrack(fact.platform, { part: "rotate" }, degrees)] : [])] };
}

function animated(fact, options, group) {
  const spec = isSimulation(fact.platform, fact.spec) ? simulated(fact.platform, fact.spec) : timingOf(fact.platform, fact.spec);
  const taken = takenOver(fact);
  const { smooth, path, distance: by, additive = taken.additive, cumulative } = spec;
  if (path) gap("curvedPath");
  if (spec.along) {
    if (group && (spec.timing.delayMs || spec.timing.iterations || spec.timing.durationMs !== group.durationMs)) gap("A path has no part of the clock of its group in the model");
    return followed(fact, group ? { ...spec, timing: group } : spec, options);
  }
  const values = ends(by === undefined ? taken.values : { by, ...taken.values });
  if ([values.from, values.to].some(Number.isNaN)) gap("Only a number has a distance");
  const all = endpoints(values, spec.frames);
  const once = { timing: spec.timing, frames: smooth ? smoothFrames(all, isRecord(smooth) ? smooth : undefined) : all };
  const run = cumulative ? piledUp(once) : once;
  const { timing, frames } = group ? grouped(run, group) : run;
  return { timing, tracks: tracksOf({ ...fact, input: madeInput(fact, spec) }, frames, { ...options, additive }) };
}

/** Animations of one element that run by the clock of a group. */
function group({ animations, spec, ...fact }, options) {
  const { timing } = timingOf(fact.platform, spec);
  if (!Array.isArray(animations)) gap("The animations of the group are not known");
  return animations.map((child) => {
    const { duration = timing.durationMs / 1000, ...given } = child.spec.arguments ?? {};
    const inner = { ...fact, ...child, spec: { ...child.spec, arguments: { ...given, duration } } };
    const run = animated(inner, options, timing);
    return { trigger: fact.trigger, timing: held(fact.platform, run.timing), tracks: run.tracks };
  });
}

const contextOf = ({ platform, spec, unit, size, source, cornerRadius, background, sizes, yAxis, colorScheme, glass, glyphs, arguments: given }, options) => ({
  platform,
  yAxis,
  colorScheme,
  unit,
  size,
  source,
  cornerRadius,
  background,
  glass,
  glyphs,
  timing: spec,
  sizes,
  // Where the container of a widget places its content.
  alignment: given?.contentAlignment,
  rtl: isRtl(options),
  origin: options.transformOrigin,
});

// Effects of one phase with one timing are one animation.
function presenceAnimations(platform, effects) {
  return effects.map(({ phase, timing, fill, ...effect }) => {
    if (timing === undefined) gap("The transition has no animation of its own; the change that shows the content gives it");
    return { trigger: presence(phase), timing: held(platform, { ...timingOf(platform, timing).timing, ...(fill ? { fill } : {}) }), ...effect };
  });
}

const transition = (fact, options) => presenceAnimations(fact.platform, transitionEffects(fact.platform, fact.transition, contextOf(fact, options)));

/** A rule's own calls with the arguments of the widget put in for `$name`. */
function filled(value, values) {
  if (typeof value === "string" && value.startsWith("$") && own(values, value.slice(1)) !== undefined) return filled(values[value.slice(1)], values);
  if (Array.isArray(value)) return value.map((item) => filled(item, values));
  if (!isRecord(value)) return value;
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, filled(item, values)]));
}

const holding = (platform, animation) => ({ ...animation, timing: held(platform, animation.timing) });
const isRtl = ({ direction }) => direction === "rtl";

/** An element shared by two screens, with the transitions of its own content. */
function shared(fact, options) {
  const { platform } = fact;
  if (!isShared(platform, fact)) return [];
  const { rule, values, change: moved, above } = sharedElement(fact, isRtl(options), filled, options);
  return [...above, holding(platform, moved), ...phases(fact, rule, values, options)];
}

/** The animations of content that a rule shows and hides. */
function phases(fact, rule, values, options) {
  const built = builtEffects(fact.platform, rule, values, { ...contextOf(fact, options), filled });
  if (built) return built.map(({ phase, ...effect }) => holding(fact.platform, { trigger: presence(phase), ...effect }));
  return ["enter", "exit"].filter((phase) => rule[phase]).flatMap((phase) => {
    const value = typeof rule[phase] === "string" ? values[rule[phase]] : filled(rule[phase], values);
    const effects = transitionEffects(fact.platform, value, contextOf(fact, options));
    return presenceAnimations(fact.platform, effects.filter((effect) => effect.phase === phase));
  });
}

/** A null timing says that the box takes its new size at once. So do an argument that is off, and
 * one with the name of a transition that does not run. */
function takesSizeAtOnce({ timing, when, unless = {} }, values) {
  const isNamed = ([argument, name]) => String(values[argument]).toLowerCase().endsWith(name);
  return values[timing] === null || (when !== undefined && values[when] !== true) || Object.entries(unless).some(isNamed);
}

/** When an item among several has its turn, as shares of the whole: the first begins at once,
 * and the last one at `last`. */
function turns({ place, count, ...phases }, given) {
  const [index, items] = [place, count].map((name) => given?.[name] ?? gap("A motion value is not known", name));
  const turn = (phase, { length, last }) => {
    const begin = items > 1 ? (last * index) / (items - 1) : 0;
    return { [`${phase}Begin`]: begin, [`${phase}End`]: Math.min(begin + length, 1) };
  };
  return Object.assign({}, ...Object.entries(phases).map(([phase, course]) => turn(phase, course)));
}

function widget(fact, options) {
  const { platform, type, arguments: given } = fact;
  const rule = ruleOf(platform, "widgets", type);
  if (!rule) gap("The widget has no motion rule", type);
  if (typeof rule.open === "string") gap(rule.open, type);
  if (rule.animates) {
    const inputs = fact.inputs ?? gap("The arguments the widget animates are not known", type);
    return change({ platform, inputs: inputs.map((name) => `${rule.animates}.${name}`), spec: { type: "ImplicitlyAnimatedWidget", arguments: given } });
  }
  if (rule.mark) return [holding(platform, markMotion(platform, rule, given, { filled, trigger: fact.trigger, isShown: fact.isShown }))];
  if (rule.level) return [levelMotion(platform, rule, given, { picture: fact.picture, filled, origin: options.transformOrigin, rtl: isRtl(options) })];
  if (rule.marquee) return marqueeMotion(platform, rule, given, fact, isRtl(options)).map((animation) => holding(platform, animation));
  if (rule.glow || rule.stretch) return overscrollMotion(platform, rule, given, fact);
  if (rule.bounce) return bounceMotion(platform, argumentsOf(rule, given), fact, (zoomScale, to) => timingOf(platform, { type: rule.zooms, arguments: { zoomScale, to } }).timing);
  if (rule.raises) return raisedMotion(platform, rule, given, fact);
  if (rule.holds) return heldMotion(platform, rule, given, fact);
  if (rule.flies) return flyingBarMotion(platform, rule, given, fact, isRtl(options));
  if (rule.pulled) return pulledBarMotion(platform, rule, given, fact);
  if (rule.splash) return splashMotion(platform, rule, given, { ...fact, filled }).map((animation) => holding(platform, animation));
  if (rule.sparkle) return sparkleMotion(platform, rule, given, fact).map((animation) => holding(platform, animation));
  if (rule.progress) return [progressMotion(platform, rule, argumentsOf(rule, given))];
  const values = { ...argumentsOf(rule, given), ...(rule.among ? turns(rule.among, given) : {}) };
  const way = fact.backwards && rule.back ? rule.back : rule;
  const found = way.stack ? stacked(fact, way.stack, values, phases(fact, way, values, options)) : phases(fact, way, values, options);
  if (!way.resize || takesSizeAtOnce(way.resize, values)) return found;
  const spec = values[way.resize.timing] ?? filled(way.resize.timing, values);
  return [...found, holding(platform, boxChange(platform, way.resize, values, spec, { ...options, rtl: isRtl(options), carrier: fact.carrier }))];
}

/** The order of the two contents while both show. The content that comes has the z-index of its
 * transform, and the one that goes keeps the z-index it came with, which the fact gives; with equal
 * ones the content that comes is above (AnimatedContent). */
function stacked(fact, stack, values, found) {
  const target = numberOf(fact.platform, values[stack.target], stack.target);
  const given = fact[stack.initial];
  if (given === undefined && target !== 0) gap("stackOrder");
  const initial = given === undefined ? 0 : numberOf(fact.platform, given, stack.initial);
  if (initial === target) return found;
  const held = (value) => ({ property: "zIndex", keyframes: [0, 1].map((offset) => ({ offset, value: { kind: "number", value } })) });
  const first = (phase) => found.findIndex(({ trigger }) => trigger?.phase === phase);
  const [enter, exit] = [first("enter"), first("exit")];
  if (enter < 0 || exit < 0) gap("The order of the contents needs both of them to animate", fact.type);
  return found.map((animation, index) =>
    index === enter ? { ...animation, tracks: [...animation.tracks, held(target)] } : index === exit ? { ...animation, tracks: [...animation.tracks, held(initial)] } : animation,
  );
}

/** A number or percentage of an Android animation resource. */
/** The units of an Android dimension (resources: "Dimension") that the model has. */
const DIMENSIONS = { dp: "dp", dip: "dp", sp: "sp", px: "px" };

function resourceValue(value, what, moves = false) {
  if (typeof value !== "string") return value;
  // A compiled resource holds dimensions and shares as complex values.
  const dimension = value.match(/^(-?[\d.]+)(dp|dip|sp|px)$/);
  if (dimension) return { value: complexOf(Number(dimension[1])), unit: DIMENSIONS[dimension[2]] };
  const share = value.match(/^(-?[\d.]+)%(p?)$/);
  if (!share) return Number.isFinite(Number(value)) ? Number(value) : gap("A motion value is not known", what);
  const fraction = complexOf(Number(share[1]), 0.01);
  if (!share[2]) return { fraction };
  return moves ? { container: fraction } : gap("parentShare", what);
}

function pivotOf(rule, given) {
  if (!rule.pivot) return undefined;
  // Without a pivot the point is the first corner of the view.
  return rule.pivot.map((name) => {
    const value = resourceValue(given[name] ?? 0, name);
    return isRecord(value) && !value.unit ? value.fraction : value === 0 ? 0 : gap("pixelPivot", name);
  });
}

function effectTracks(platform, name, rule, given, context) {
  for (const need of rule.needs ?? []) if (given[need] === undefined) gap("A motion value is not known", need);
  if (rule.extends) return extendTracks({ read: (key) => given[key] === undefined ? undefined : resourceValue(given[key], key), size: context.size });
  const read = (field) => {
    const names = rule[field];
    // A scale that is a share is one of the view's own size: the view is that share as large.
    const scaled = (value) => (rule.part === "scale" && isRecord(value) && Number.isFinite(value.fraction) ? value.fraction : value);
    const value = (key) => scaled(resourceValue(given[key] ?? rule.defaults?.[key] ?? rule.rest, key, rule.part === "translate"));
    return Array.isArray(names) ? names.map(value) : value(names);
  };
  const frames = [{ offset: 0, value: read("from") }, { offset: 1, value: read("to") }];
  const pivot = pivotOf(rule, given);
  if (rule.part === "scale") return scaleTracks(platform, frames, pivot, context.origin);
  if (rule.part === "rotate") return rotateTracks(platform, frames, pivot, context.origin);
  if (rule.part) return [partTrack(platform, rule, frames, context.unit)];
  return [{ property: rule.property, keyframes: frames.map(({ offset, value }) => ({ offset, value: { kind: "number", value: numberOf(platform, value, name) } })) }];
}

const TIMES = ["duration", "startOffset", "interpolator", "repeatCount", "repeatMode", "fillAfter", "fillBefore"];

// A set gives its children the duration, the repeat mode and the fill it names, adds its
// start offset, and shares its interpolator unless told otherwise.
function childArguments(set, child) {
  const merged = { ...child };
  for (const name of ["duration", "repeatMode", "fillAfter", "fillBefore"]) if (set[name] !== undefined) merged[name] = set[name];
  if (set.startOffset) merged.startOffset = set.startOffset + (child.startOffset ?? 0);
  if (set.interpolator !== undefined && set.shareInterpolator !== false) merged.interpolator = set.interpolator;
  return merged;
}

/** A child of a group with a layout animation starts its animation later by its `place`
 * (motion-layout-delays.mjs): the controller sets the start offset of the whole animation. */
function laidOut({ layoutAnimation, place, ...fact }) {
  const wait = layoutDelay(fact.platform, layoutAnimation, place, fact);
  return { ...fact, arguments: { ...fact.arguments, startOffset: wait + (fact.arguments?.startOffset ?? 0) } };
}

function effect(fact, options) {
  if (fact.layoutAnimation) return effect(laidOut(fact), options);
  const { platform, type, arguments: given = {}, children = [] } = fact;
  const rule = ruleOf(platform, "effects", type) ?? gap("The effect is not known", type);
  if (rule.open) gap(rule.open, type);
  if (rule.group) return children.flatMap((child) => effect({ ...fact, children: undefined, ...child, arguments: childArguments(given, child.arguments ?? {}) }, options));
  const times = Object.fromEntries(TIMES.filter((name) => given[name] !== undefined).map((name) => [name, given[name]]));
  const { timing } = timingOf(platform, { type: "animation", arguments: times });
  return [{ trigger: fact.trigger, timing, tracks: effectTracks(platform, type, rule, given, contextOf(fact, options)) }];
}

const bodies = (fact) => bodyMotion(fact).map((animation) => holding(fact.platform, animation));

/** An effect of a symbol, which starts as the symbol comes or goes where the fact has a `phase`.
 * Only an effect that stays holds its end: a round hands over to the next one. */
const symbol = (fact, options) => symbolMotion(fact, options).map((animation) => ({ trigger: fact.phase ? presence(fact.phase) : fact.trigger, ...animation }));

/** The value of a view that goes through phases. */
function throughPhases(fact, options) {
  return phaseMotion(fact, timingOf).map(({ timing, frames }) => ({ trigger: fact.trigger, timing: held(fact.platform, timing), tracks: tracksOf(fact, frames, options) }));
}

/** An effect that follows the scroll position. */
function scroll(fact, options) {
  const { frames, ...run } = scrolled(fact);
  return [{ ...run, tracks: tracksOf(fact, frames, options) }];
}

/** Content that the application scrolls or that grows, by the timing of the transaction. */
const scrollTo = (fact) => scrollToMotion(fact, fact.spec && held(fact.platform, timingOf(fact.platform, fact.spec).timing));

const started = (fact, options) => startedMotion(fact, (inner, frames) => tracksOf(inner, frames, options));

const navigation = (fact, options) => navigationMotion(fact, { effect: (inner) => effect(inner, options), animate: (inner) => animate(inner, options) });

const windowTransition = (fact, options) =>
  String(fact.attribute).includes("SharedElement") ? sharedTransitionMotion(fact, { shared: (inner) => shared(inner, options) }) : windowTransitionMotion(fact, { animate: (inner) => animate(inner, options) });

const sceneTransition = (fact, options) => sceneMotion(fact, { animate: (inner) => animate(inner, options), shared: (inner) => shared(inner, options) });

const popupTransition = (fact, options) => popupTransitionMotion(fact, { animate: (inner) => animate(inner, options) });

const windowMove = (fact, options) => windowMoveMotion(fact, { effect: (inner) => effect(inner, options) });

const KINDS = { change, animate, started, navigation, navigationBackdrop: backdropMotion, windowMove, windowTransition, sceneTransition, popupTransition, phases: throughPhases, group, transition, widget, shared, effect, bodies, scroll, scrollTo, symbol, pictures: pictureMotion, animatedVector: (fact, options) => vectorMotion(fact, options, animate), animatedSelector: (fact, options) => selectorMotion(fact, options, animate), route: (fact, options) => routeMotion(fact, options, widget) };

/** The animations of one element and the nodes that the platform adds for them:
 * `{ animations, parts, unresolved }`. A part has a `place`: last `inside` the element,
 * `under` its other content, or `before` or `after` it in its parent, whose box it then covers.
 * One that stands for a glyph has its `text`. `options.convert` converts the style facts of one element, `target` is its node, `direction` its writing direction,
 * `transformOrigin` its own origin as shares of its size, and `ownTransform` says that its
 * style has a transform. */
export function nativeMotion(facts, options) {
  const animations = [];
  const parts = new Map();
  const unresolved = [];
  const settings = { transformOrigin: [0.5, 0.5], ...options };
  for (const { from, ...written } of facts) {
    try {
      const fact = { from, ...withGiven(written) };
      const kind = own(KINDS, fact.motion) ?? gap("The kind of motion is not known", fact.motion);
      for (const animation of withFadeCuts(fact.platform, kind(fact, settings))) {
        const { trigger, part, node, ...rest } = animation;
        const id = `${options.target}/motion-${animations.length + 1}`;
        const target = part ? `${options.target}/${part.id}` : (node ?? options.target);
        if (part) parts.set(target, { ...part, id: target });
        animations.push({ id, target, ...(trigger ? { trigger } : {}), ...rest, order: animations.length, location: from.location });
      }
    } catch (error) {
      if (!(error instanceof MotionGap)) throw error;
      unresolved.push({ ...from, reason: error.message });
    }
  }
  return { animations, parts: [...parts.values()], unresolved };
}

