type Data = Record<string, any>;
import { physics } from "./rust.mts";
// Motion facts of one native element as animations of the model (source model §9).
//
// A fact has `platform`, `from`, where the platform tells the way back from the way there
// `backwards`, and one `motion`:
// - `change`: values of `inputs`, or the `box` (`position`, `size` or `both`), move by
//   `spec` when the application changes them; the box may take a `path`;
// - `animate`: `input` runs through `values` (`from`, `by`, `to`) or the keyframes of `spec`; one
//   that takes over from an animation under way has what is `shown` then (motion-geometry.mts), and
//   one of a layer may be `removedAfter` some seconds;
// - `phases`: `input` goes through `phases` with one of `animations` on the way to each, without end or
//   `once` (motion-phases.mts);
// - `group`: several `animations`, each an `animate` fact, run by the clock of `spec`;
// - `transition`: `transition` says how the element appears and goes away; a piece of `glass` has
//   the other pieces around it (motion-glass.mts), and a text whose `glyphs` change has those of
//   both texts (motion-glyphs.mts);
// - `widget`: a widget of the platform animates its content by itself;
// - `shared`: the element comes from the box of `matched` on another screen, and `cutBy` is the
//   nearest shared element around it with a cut of its own;
// - `effect`: a view animation resource, such as `<alpha>` in a `<set>`; on a child of a group
//   with a `layoutAnimation`, it waits by the child's `place` (motion-solvers.mts);
// - `scroll`: `input` has one of the `values` by the place of the element in its scroll view;
// - `scrollTo`: the content of a scroll view moves to a `target` in it, or gets another size
//   (motion-solvers.mts);
// - `started`: the application starts, snaps, stops or seeks a value with `call`, and the facts
//   around it give the values on both sides (motion-started.mts);
// - `pictures`: a sequence of `pictures` takes the place of the element's own, or of its background
//   with `asBackground` (motion-pictures.mts);
// - `symbol`: an `effect` of Apple's symbols (motion-symbols.mts);
// - `animatedVector`: the animators of an Android animated vector run on the nodes of its vector
//   (motion-assembly.mts), and `animatedSelector`: an Android animated selector runs the transition
//   between the items its view changes between (motion-assembly.mts);
// - `route`: the page of a Flutter page route that is pushed, or the page below it, moves by the
//   transition its route and theme choose (motion-routes.mts);
// - `bodies`: physics move the element among other items (motion-bodies.mts);
// - `navigation`: an Android window or fragment comes or goes by its window animation style
//   (motion-assembly.mts), `navigationBackdrop`: the screen under the windows of a navigation
//   (motion-assembly.mts), `windowMove`: a shown window whose frame moves (motion-assembly.mts),
//   and `windowTransition`: its views do by the transition of a side of
//   the navigation (motion-assembly.mts);
// - `sceneTransition`: the views of an Android scene root change to those of another scene
//   (motion-assembly.mts), and `popupTransition`: an Android popup comes or goes by the
//   transition of its style (motion-assembly.mts).
// `given` has the values that the source reads from the running application (motion-given.mts).
import {
  bounceMotion,
  overscrollMotion,
  pulledBarMotion,
  isSimulation,
  simulated,
} from "./motion-release.mts";
import {
  selectorMotion,
  vectorMotion,
  navigationMotion,
  backdropMotion,
  windowMoveMotion,
  windowTransitionMotion,
  popupTransitionMotion,
  sceneMotion,
} from "./motion-assembly.mts";
import {
  widgetPlan,
  gap,
  isRecord,
  MotionGap,
  motion,
  motionTable,
  own,
  prepare,
  ruleOf,
} from "./motion-table.mts";
import { bodyMotion } from "./motion-bodies.mts";
import { withFadeCuts } from "./drawing.mts";
import { removedAfter, withGiven } from "./motion-given.mts";
import { grouped, madeInput, piledUp } from "./motion-layers.mts";
import { smoothFrames } from "./motion-outlines.mts";
import { markMotion } from "./motion-marks.mts";
import {
  bent,
  boxChange,
  changedBox,
  heldMotion,
  isShared,
  raisedMotion,
  sharedElement,
} from "./motion-shared.mts";
import { flyingBarMotion } from "./motion-flying-bars.mts";
import {
  alongPath,
  scrolled,
  scrollToMotion,
  framesAlong,
  layoutStart,
} from "./motion-solvers.mts";
import { pictureMotion, progressMotion } from "./motion-pictures.mts";
import { routeMotion } from "./motion-routes.mts";
import { phaseMotion } from "./motion-phases.mts";
import { startedMotion } from "./motion-started.mts";
import { builtEffects } from "./motion-builders.mts";
import { marqueeMotion, levelMotion } from "./motion-visual.mts";
import { sparkleMotion } from "./motion-sparkles.mts";
import { splashMotion } from "./motion-splashes.mts";
import { changeTiming, timingOf } from "./motion-timing.mts";
import { symbolMotion } from "./motion-symbols.mts";
import { takenOver } from "./motion-geometry.mts";
import { changedProperties, partTrack, tracksOf } from "./motion-tracks.mts";
import { rotateTracks, scaleTracks, transitionEffects } from "./motion-transitions.mts";

/** The timing of an effect that is not inside a repetition holds its ends, unless the spec
 * says otherwise. */
function held(platform: string, timing: any) {
  const { fill = motionTable(platform).fill, ...rest } = timing;
  return fill && fill !== "none" ? { ...rest, fill } : rest;
}

const presence = (phase: any) => ({ kind: "presence", phase });

const assemble = (action: string, input: unknown) => motion({ assemble: action }, input);

function endpoints(values: Data, frames: any[] = []) {
  const plan = assemble(
    "endpoints",
    frames.map(({ offset, value }: Data) => ({
      offset,
      defined: value !== undefined,
    })),
  );
  const easing = frames[plan.easing]?.easing;
  return [
    ...(plan.start ? [{ offset: 0, value: values?.from, ...(easing ? { easing } : {}) }] : []),
    ...plan.indices.map((index: number) => frames[index]),
    ...(plan.end ? [{ offset: 1, value: values?.to }] : []),
  ];
}

function change({ platform, inputs = [], box, path, spec, backwards }: Data, options: any = {}) {
  const { timing, frames, path: along } = changeTiming(platform, spec, backwards);
  if (along && inputs.length) gap("curvedPath");
  if (frames) gap("Keyframes with values of their own need the input they are for");
  const tracks = changedProperties(platform, inputs).map((property: any) => ({ property }));
  const moved = { trigger: { kind: "change" }, timing: held(platform, timing) };
  return [
    ...(tracks.length ? [{ ...moved, tracks }] : []),
    ...(box
      ? [
          {
            ...moved,
            ...bent(
              platform,
              changedBox(platform, box),
              { timing: moved.timing, path: along },
              path,
              options,
            ),
          },
        ]
      : []),
  ];
}

// Core Animation can name the distance instead of one of the ends.
function ends({ from, by, to }: Data = {}) {
  if (by === undefined) return { from, to };
  return prepare("ends", { from, by, to });
}

/** The properties that take the first and the second coordinate of a path as it is followed. */
function follow(fact: Data, options: any) {
  const { timing, frames } = timingOf(fact.platform, fact.spec);
  if (frames) gap("A path of values has no keyframes of its own");
  const along = framesAlong(options.segments(fact.pathData));
  const tracks = (fact.inputs ?? []).flatMap((input: string, axis: any) =>
    input
      ? tracksOf(
          { ...fact, input },
          along.map(({ offset, value }: Data) => ({ offset, value: value[axis] })),
          options,
        )
      : [],
  );
  if (!tracks.length) gap("The properties that follow the path are not known");
  return [{ trigger: fact.trigger, timing: held(fact.platform, timing), tracks }];
}

function animate(fact: Data, options: any) {
  if (fact.pathData !== undefined) return follow(fact, options);
  const { timing, tracks } = animated(fact, options);
  const animation = { trigger: fact.trigger, timing: held(fact.platform, timing), tracks };
  return fact.removedAfter === undefined ? [animation] : removedAfter(animation, fact.removedAfter);
}

/** The layer goes along the path of its spec. */
function followed(fact: Data, { timing, along: { path, ...how }, additive }: Data, options: any) {
  if (!ruleOf(fact.platform, "properties", fact.input)?.placed) gap("curvedPath");
  const ways = alongPath({
    segments: typeof path === "string" ? options.segments(path) : path,
    ...how,
  });
  const { degrees, ...axes } = ways;
  const tracks = Object.entries(axes).flatMap(([axis, frames]: any) =>
    tracksOf({ ...fact, input: `position.${axis}` }, frames, { ...options, additive }),
  );
  return {
    timing,
    tracks: [
      ...tracks,
      ...(degrees ? [partTrack(fact.platform, { part: "rotate" }, degrees)] : []),
    ],
  };
}

function animated(fact: Data, options: any, group?: Data) {
  const spec = isSimulation(fact.platform, fact.spec)
    ? simulated(fact.platform, fact.spec)
    : timingOf(fact.platform, fact.spec);
  const taken = takenOver(fact);
  const { smooth, path, distance: by, additive = taken.additive, cumulative } = spec;
  if (path) gap("curvedPath");
  if (spec.along) {
    if (
      group &&
      !physics.group_path(
        Number(!!spec.timing.delayMs),
        Number(!!spec.timing.iterations),
        Number(spec.timing.durationMs === group.durationMs),
      )
    )
      gap("A path has no part of the clock of its group in the model");
    return followed(fact, group ? { ...spec, timing: group } : spec, options);
  }
  const values = ends(by === undefined ? taken.values : { by, ...taken.values });
  if ([values.from, values.to].some(Number.isNaN)) gap("Only a number has a distance");
  const all = endpoints(values, spec.frames);
  const once = {
    timing: spec.timing,
    frames: smooth ? smoothFrames(all, isRecord(smooth) ? smooth : undefined) : all,
  };
  const run = cumulative ? piledUp(once) : once;
  const { timing, frames } = group ? grouped(run, group) : run;
  return {
    timing,
    tracks: tracksOf({ ...fact, input: madeInput(fact, spec) }, frames, { ...options, additive }),
  };
}

/** Animations of one element that run by the clock of a group. */
function group({ animations, spec, ...fact }: Data, options: any) {
  const { timing } = timingOf(fact.platform, spec);
  if (!Array.isArray(animations)) gap("The animations of the group are not known");
  return animations.map((child: any) => {
    const { duration = physics.group_seconds(timing.durationMs), ...given } =
      child.spec.arguments ?? {};
    const inner = { ...fact, ...child, spec: { ...child.spec, arguments: { ...given, duration } } };
    const run = animated(inner, options, timing);
    return { trigger: fact.trigger, timing: held(fact.platform, run.timing), tracks: run.tracks };
  });
}

const contextOf = (
  {
    platform,
    spec,
    unit,
    size,
    source,
    cornerRadius,
    background,
    sizes,
    yAxis,
    colorScheme,
    glass,
    glyphs,
    arguments: given,
  }: Data,
  options: any,
) => ({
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
function presenceAnimations(platform: string, effects: any) {
  return effects.map(({ phase, timing, fill, ...effect }: Data) => {
    if (timing === undefined)
      gap("The transition has no animation of its own; the change that shows the content gives it");
    return {
      trigger: presence(phase),
      timing: held(platform, { ...timingOf(platform, timing).timing, ...(fill ? { fill } : {}) }),
      ...effect,
    };
  });
}

const transition = (fact: Data, options: any) =>
  presenceAnimations(
    fact.platform,
    transitionEffects(fact.platform, fact.transition, contextOf(fact, options)),
  );

/** A rule's own calls with the arguments of the widget put in for `$name`. */
function filled(value: any, values: Data): any {
  if (
    typeof value === "string" &&
    value.startsWith("$") &&
    own(values, value.slice(1)) !== undefined
  )
    return filled(values[value.slice(1)], values);
  if (Array.isArray(value)) return value.map((item: any) => filled(item, values));
  if (!isRecord(value)) return value;
  return Object.fromEntries(
    Object.entries(value).map(([key, item]: any) => [key, filled(item, values)]),
  );
}

const holding = (platform: string, animation: any) => ({
  ...animation,
  timing: held(platform, animation.timing),
});
const isRtl = ({ direction }: Data) => direction === "rtl";

/** An element shared by two screens, with the transitions of its own content. */
function shared(fact: Data, options: any) {
  const { platform } = fact;
  if (!isShared(platform, fact)) return [];
  const {
    rule,
    values,
    change: moved,
    above,
  } = sharedElement(fact, isRtl(options), filled, options);
  return [...above, holding(platform, moved), ...phases(fact, rule, values, options)];
}

/** The animations of content that a rule shows and hides. */
function phases(fact: Data, rule: Data, values: Data, options: any) {
  const built = builtEffects(fact.platform, rule, values, { ...contextOf(fact, options), filled });
  if (built)
    return built.map(({ phase, ...effect }: Data) =>
      holding(fact.platform, { trigger: presence(phase), ...effect }),
    );
  return ["enter", "exit"]
    .filter((phase: any) => rule[phase])
    .flatMap((phase: any) => {
      const value =
        typeof rule[phase] === "string" ? values[rule[phase]] : filled(rule[phase], values);
      const effects = transitionEffects(fact.platform, value, contextOf(fact, options));
      return presenceAnimations(
        fact.platform,
        effects.filter((effect: any) => effect.phase === phase),
      );
    });
}

/** A null timing says that the box takes its new size at once. So do an argument that is off, and
 * one with the name of a transition that does not run. */
function takesSizeAtOnce(rule: Data, values: Data) {
  const names = Object.fromEntries(
    Object.keys(rule.unless ?? {}).map((key: any) => [key, String(values[key])]),
  );
  return !assemble("resize", {
    rule,
    names,
    disabled: values[rule.timing] === null,
    enabled: values[rule.when] === true,
  });
}

function turns(rule: Data, given: any) {
  const read = (name: string) => (given?.[name] == null ? undefined : Number(given[name]));
  const offsets = assemble("turns", { rule, place: read(rule.place), count: read(rule.count) });
  // A nonnumeric argument is distinct from a missing one. Its offset
  // must reach the clock's normal validation when the rule uses it.
  for (const key of Object.keys(offsets)) offsets[key] ??= NaN;
  return offsets;
}

function widget(fact: Data, options: any) {
  const { platform, type, arguments: given } = fact;
  const { rule, handler, values, among } = widgetPlan(fact);
  if (handler === "animates") {
    const inputs = fact.inputs ?? gap("The arguments the widget animates are not known", type);
    return change({
      platform,
      inputs: inputs.map((name: string) => `${rule.animates}.${name}`),
      spec: { type: "ImplicitlyAnimatedWidget", arguments: given },
    });
  }
  if (handler === "mark")
    return [
      holding(
        platform,
        markMotion(platform, rule, given, { filled, trigger: fact.trigger, isShown: fact.isShown }),
      ),
    ];
  if (handler === "level")
    return [
      levelMotion(platform, rule, given, {
        picture: fact.picture,
        filled,
        rotateTracks,
        origin: options.transformOrigin,
        rtl: isRtl(options),
      }),
    ];
  if (handler === "marquee")
    return marqueeMotion(platform, rule, given, fact, isRtl(options)).map((animation: any) =>
      holding(platform, animation),
    );
  if (handler === "glow" || handler === "stretch")
    return overscrollMotion(platform, rule, given, fact);
  if (handler === "bounce")
    return bounceMotion(
      platform,
      values,
      fact,
      (zoomScale: any, to: any) =>
        timingOf(platform, { type: rule.zooms, arguments: { zoomScale, to } }).timing,
    );
  if (handler === "raises") return raisedMotion(platform, rule, given, fact);
  if (handler === "holds") return heldMotion(platform, rule, given, fact);
  if (handler === "flies") return flyingBarMotion(platform, rule, given, fact, isRtl(options));
  if (handler === "pulled") return pulledBarMotion(platform, rule, given, fact);
  if (handler === "splash")
    return splashMotion(platform, rule, given, { ...fact, filled }).map((animation: any) =>
      holding(platform, animation),
    );
  if (handler === "sparkle")
    return sparkleMotion(platform, rule, given, fact).map((animation: any) =>
      holding(platform, animation),
    );
  if (handler === "progress") return [progressMotion(platform, rule, values)];
  if (among) Object.assign(values, turns(among, given));
  const animations = phases(fact, rule, values, options);
  const found = rule.stack ? stacked(fact, rule.stack, values, animations) : animations;
  if (!rule.resize || takesSizeAtOnce(rule.resize, values)) return found;
  const spec = values[rule.resize.timing] ?? filled(rule.resize.timing, values);
  return [
    ...found,
    holding(
      platform,
      boxChange(platform, rule.resize, values, spec, {
        ...options,
        rtl: isRtl(options),
        carrier: fact.carrier,
      }),
    ),
  ];
}

/** The order of the two contents while both show. The content that comes has the z-index of its
 * transform, and the one that goes keeps the z-index it came with, which the fact gives; with equal
 * ones the content that comes is above (AnimatedContent). */
function stacked(fact: Data, rule: Data, values: Data, found: any) {
  const additions = assemble("stack", {
    platform: fact.platform,
    type: fact.type,
    rule,
    target: values[rule.target],
    initial: fact[rule.initial],
    phases: found.map(({ trigger }: Data) => trigger?.phase),
  });
  return found.map((animation: any, i: number) =>
    additions[i] ? { ...animation, tracks: [...animation.tracks, additions[i]] } : animation,
  );
}

// Keep interpolator handles and unrelated SDK arguments off the bridge.
// Number handles the platform's unsuffixed strings, including hex literals.
function effectTracks(platform: string, type: string, rule: Data, args: any, context: any) {
  const fields = rule.extends
    ? Object.keys(args).filter((name: string) =>
        /^(from|to)Extend(Left|Right|Top|Bottom)$/.test(name),
      )
    : [rule.from, rule.to, ...(rule.pivot ?? [])].flat();
  const given = Object.fromEntries(fields.map((name: string) => [name, args[name]]));
  const scalars = Object.fromEntries(
    Object.entries(given)
      .filter(([, value]: any) => typeof value === "string" || (rule.extends && !isRecord(value)))
      .map(([key, value]: any) => [key, Number(value)]),
  );
  const { frames, pivot, tracks } = assemble("effect", {
    platform,
    type,
    rule,
    given,
    scalars,
    size: { width: context.size?.width, height: context.size?.height },
  });
  if (rule.extends) {
    for (const { value } of tracks[0].keyframes)
      for (const length of Object.values<Data>(value.operations[0]))
        if (length.value?.nonFinite) length.value = Number(length.value.nonFinite);
  }
  if (tracks) return tracks;
  if (rule.part === "scale") return scaleTracks(platform, frames, pivot, context.origin);
  if (rule.part === "rotate") return rotateTracks(platform, frames, pivot, context.origin);
  return [partTrack(platform, rule, frames, context.unit)];
}

const TIMES = [
  "duration",
  "startOffset",
  "interpolator",
  "repeatCount",
  "repeatMode",
  "fillAfter",
  "fillBefore",
];

// A set gives its children the duration, the repeat mode and the fill it names, adds its
// start offset, and shares its interpolator unless told otherwise.
function childrenOf(set: any) {
  const flags = Object.fromEntries(TIMES.map((key: any) => [key, set[key] !== undefined]));
  const plan = assemble("child", {
    ...flags,
    startOffset: !!set.startOffset,
    share: set.shareInterpolator !== false,
  });
  return (child: any = {}) => {
    const merged = { ...child };
    for (const name of plan.names) merged[name] = set[name];
    if (plan.offset) {
      const base = set.startOffset,
        offset = child.startOffset ?? 0;
      merged.startOffset =
        typeof base === "number" && typeof offset === "number"
          ? physics.group_offset(base, offset)
          : base + offset;
    }
    return merged;
  };
}

/** A child of a group with a layout animation starts its animation later by its `place`
 * (motion-solvers.mts): the controller sets the start offset of the whole animation. */
function laidOut({ layoutAnimation, place, ...fact }: Data) {
  const startOffset = layoutStart(fact.platform, layoutAnimation, place, fact);
  fact.arguments = { ...fact.arguments, startOffset };
  return fact;
}

function effect(fact: Data, options: any) {
  if (fact.layoutAnimation) return effect(laidOut(fact), options);
  const { platform, type, arguments: given = {}, children = [] } = fact;
  const rule = ruleOf(platform, "effects", type) ?? gap("The effect is not known", type);
  if (rule.open) gap(rule.open, type);
  if (rule.group) {
    const inherit = childrenOf(given);
    return children.flatMap((child: any) =>
      effect(
        {
          ...fact,
          children: undefined,
          ...child,
          arguments: inherit(child.arguments ?? {}),
        },
        options,
      ),
    );
  }
  const times = Object.fromEntries(
    TIMES.filter((name: string) => given[name] !== undefined).map((name: string) => [
      name,
      given[name],
    ]),
  );
  const { timing } = timingOf(platform, { type: "animation", arguments: times });
  return [
    {
      trigger: fact.trigger,
      timing,
      tracks: effectTracks(platform, type, rule, given, contextOf(fact, options)),
    },
  ];
}

const bodies = (fact: Data) =>
  bodyMotion(fact).map((animation: any) => holding(fact.platform, animation));

/** An effect of a symbol, which starts as the symbol comes or goes where the fact has a `phase`.
 * Only an effect that stays holds its end: a round hands over to the next one. */
const symbol = (fact: Data, options: any) =>
  symbolMotion(fact, options).map((animation: any) => ({
    trigger: fact.phase ? presence(fact.phase) : fact.trigger,
    ...animation,
  }));

/** The value of a view that goes through phases. */
function throughPhases(fact: Data, options: any) {
  return phaseMotion(fact, timingOf).map(({ timing, frames }: Data) => ({
    trigger: fact.trigger,
    timing: held(fact.platform, timing),
    tracks: tracksOf(fact, frames, options),
  }));
}

/** An effect that follows the scroll position. */
function scroll(fact: Data, options: any) {
  const { frames, ...run } = scrolled(fact);
  return [{ ...run, tracks: tracksOf(fact, frames, options) }];
}

/** Content that the application scrolls or that grows, by the timing of the transaction. */
const scrollTo = (fact: Data) =>
  scrollToMotion(fact, fact.spec && held(fact.platform, timingOf(fact.platform, fact.spec).timing));

const started = (fact: Data, options: any) =>
  startedMotion(fact, (inner: any, frames: any[]) => tracksOf(inner, frames, options));

const navigation = (fact: Data, options: any) =>
  navigationMotion(fact, {
    effect: (inner: any) => effect(inner, options),
    animate: (inner: any) => animate(inner, options),
  });

const windowTransition = (fact: Data, options: any) =>
  windowTransitionMotion(fact, {
    shared: (inner: any) => shared(inner, options),
    animate: (inner: any) => animate(inner, options),
  });

const sceneTransition = (fact: Data, options: any) =>
  sceneMotion(fact, {
    animate: (inner: any) => animate(inner, options),
    shared: (inner: any) => shared(inner, options),
  });

const popupTransition = (fact: Data, options: any) =>
  popupTransitionMotion(fact, { animate: (inner: any) => animate(inner, options) });

const windowMove = (fact: Data, options: any) =>
  windowMoveMotion(fact, { effect: (inner: any) => effect(inner, options) });

const KINDS: Data = {
  change,
  animate,
  started,
  navigation,
  navigationBackdrop: backdropMotion,
  windowMove,
  windowTransition,
  sceneTransition,
  popupTransition,
  phases: throughPhases,
  group,
  transition,
  widget,
  shared,
  effect,
  bodies,
  scroll,
  scrollTo,
  symbol,
  pictures: pictureMotion,
  animatedVector: (fact: Data, options: any) => vectorMotion(fact, options, animate),
  animatedSelector: (fact: Data, options: any) => selectorMotion(fact, options, animate),
  route: (fact: Data, options: any) => routeMotion(fact, options, widget),
};

/** The animations of one element and the nodes that the platform adds for them:
 * `{ animations, parts, unresolved }`. A part has a `place`: last `inside` the element,
 * `under` its other content, or `before` or `after` it in its parent, whose box it then covers.
 * One that stands for a glyph has its `text`. `options.convert` converts the style facts of one element, `target` is its node, `direction` its writing direction,
 * `transformOrigin` its own origin as shares of its size, and `ownTransform` says that its
 * style has a transform. */
export function nativeMotion(facts: any, options: any) {
  const animations: Data[] = [];
  const parts = new Map();
  const unresolved = [];
  const settings = { transformOrigin: [0.5, 0.5], ...options };
  for (const { from, ...written } of facts) {
    try {
      const fact = { from, ...withGiven(written) };
      const kind = own(KINDS, fact.motion) ?? gap("The kind of motion is not known", fact.motion);
      const emitted = withFadeCuts(fact.platform, kind(fact, settings)) as Data[];
      const plans = assemble("output", {
        start: animations.length,
        rows: emitted.map(({ part, node, trigger }) => ({
          part: !!part,
          node: node != null,
          trigger: !!trigger,
        })),
      });
      for (const [index, animation] of emitted.entries()) {
        const plan = plans[index];
        const { trigger, part, node, ...rest } = animation;
        const id = `${options.target}${plan.suffix}`;
        const target =
          plan.target === "part"
            ? `${options.target}/${part.id}`
            : plan.target === "node"
              ? node
              : options.target;
        if (plan.target === "part") parts.set(target, { ...part, id: target });
        animations.push({
          id,
          target,
          ...(plan.trigger ? { trigger } : {}),
          ...rest,
          order: plan.order,
          location: from.location,
        });
      }
    } catch (error) {
      if (!(error instanceof MotionGap)) throw error;
      unresolved.push({ ...from, reason: error.message });
    }
  }
  return { animations, parts: [...parts.values()], unresolved };
}
