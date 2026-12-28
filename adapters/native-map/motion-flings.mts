// The SDK clock callback may close over the application. Pass only the selected
// quantities into the Rust fling solver, and keep the property handle here.
import { gap, motion, numberOf, observedNumber } from "./motion-table.mts";
import { timingOf } from "./motion-timing.mjs";
type Data = Record<string, any>;
function pagerOf(fact: Data) {
  if (fact.pageSize === undefined || fact.pageCount === undefined || !Array.isArray(fact.bounds))
    gap("pagerFling");
  if (fact.dragDelta === undefined) gap("pagerDrag");
  const number = (value: unknown, name: string) => numberOf(fact.platform, value, name);
  return {
    pageSize: number(fact.pageSize, "pageSize"),
    spacing: number(fact.pageSpacing ?? 0, "pageSpacing"),
    count: number(fact.pageCount, "pageCount"),
    bounds: fact.bounds.map((bound: unknown) => number(bound, "bounds")),
    drag: observedNumber(number(fact.dragDelta, "dragDelta")),
    rtl: fact.rtl === true,
    positions: snapPositionsOf(fact, number),
  };
}

/** Where each page snaps in the viewport: at its start, or where the layout puts it, as a carousel
 * does by its keylines (KeylineSnapPosition); the adapter gives those as `snapPositions`. */
function snapPositionsOf(fact: Data, number: (value: unknown, name: string) => number) {
  if (fact.snapPositions === undefined) return undefined;
  if (!Array.isArray(fact.snapPositions) || fact.snapPositions.length !== Number(fact.pageCount))
    gap("The snap positions are not one for each page");
  return fact.snapPositions.map((position: unknown) => number(position, "snapPositions"));
}

function pagesLimit(fact: Data, rule: Data) {
  // A snap distance that keeps the page the decay suggests limits nothing.
  if (rule.pages === "suggested") return Infinity;
  const given = fact.arguments?.[rule.snapDistance];
  if (given === undefined) return rule.pages;
  if (given?.type !== rule.atMost)
    gap("A snap distance of the application decides how far the fling goes", given?.type ?? given);
  return numberOf(
    fact.platform,
    given.arguments?.pages ?? gap("The snap distance names no number of pages"),
    "pages",
  );
}

const sample = (sample: string, values: Data) => motion({ solve: { sample } }, values);

/** A spec that the call takes, or the one it has without it. */
function specOf(fact: Data, name: string | undefined, fallback: Data) {
  const given = name === undefined ? undefined : fact.arguments?.[name];
  return typeof given === "string" ? { type: given } : (given ?? fallback);
}

/** The provider that says where the fling snaps: one of the lazy layouts, whose rules are known. */
function checkProvider(fact: Data, rule: Data) {
  if (rule.provider === undefined) return;
  const given = fact.arguments?.[rule.provider];
  const name = typeof given === "string" ? given : given?.type;
  if (!rule.providers.includes(name)) gap("snapProvider", name);
}

/** The facts of the layout and the screen that the fling needs. */
function layoutOf(fact: Data, rule: Data) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.values?.from === undefined) gap("startedValues");
  const pager = rule.kind === "pager" ? pagerOf(fact) : undefined;
  if (!pager && (fact.itemSize === undefined || !Array.isArray(fact.snapPoints))) gap("snapLayout");
  if (fact.frameMs === undefined || fact.density === undefined) gap("snapFrames");
  const number = (value: unknown, name: string) => numberOf(fact.platform, value, name);
  return {
    from: number(fact.values.from, "from"),
    velocity: number(fact.velocity, "velocity"),
    ...(pager ? { pager } : { itemSize: number(fact.itemSize, "itemSize") }),
    points: pager
      ? undefined
      : fact.snapPoints.map((point: unknown) => number(point, "snapPoints")),
    frameMs: number(fact.frameMs, "frameMs"),
    density: number(fact.density, "density"),
  };
}

// Leave the choice of SDK spec lazy. A stationary fling does not
// need a decay, and a snap already at its destination needs no spring.
function approach(fact: Data, rule: Data, layout: Data) {
  const { from, velocity, points, itemSize, frameMs, density, pager } = layout;
  // Array.from used to reject counts outside the JavaScript array range.
  if (pager && Math.trunc(pager.count) > 0xffffffff) throw new RangeError("Invalid array length");
  const input: Data = {
    platform: fact.platform,
    from,
    velocity,
    points: pager ? undefined : points,
    itemSize,
    frameMs,
    density: observedNumber(density),
    pager: !!pager,
    whole: rule.whole,
    minFlingDp: rule.minFlingDp,
  };
  if (velocity !== 0) {
    const spec = specOf(fact, rule.decaySpec, rule.decay);
    const decay = timingOf(fact.platform, {
      ...spec,
      arguments: { ...spec.arguments, initialVelocity: velocity },
    });
    if (!["points", "decay"].includes(decay.timing.easing?.kind))
      gap("The decay of the approach is not one whose place is known at each frame", spec.type);
    input.decay = { distance: decay.distance, timing: decay.timing };
  }
  if (pager) {
    const limit =
      velocity && pager.pageSize + pager.spacing !== 0 ? pagesLimit(fact, rule) : undefined;
    input.pages = {
      ...pager,
      limit: limit === Infinity ? undefined : limit,
      name: rule.positional,
      threshold: fact.arguments?.[rule.positional] ?? rule.positionalDefault,
    };
  }
  return sample("approach", input);
}

function springFrames(fact: Data, spec: Data, threshold: number, start: Data, frames: number[][]) {
  const { easing } = timingOf(fact.platform, spec).timing;
  if (easing?.kind !== "spring") gap("The way to the snap point is not a spring", spec?.type);
  const near = numberOf(
    fact.platform,
    spec.arguments?.visibilityThreshold ?? threshold,
    "visibilityThreshold",
  );
  const run = sample("snap", { ...start, spring: easing, threshold: near, frames });
  return { timing: run.timing, property: fact.input, frames: run.frames };
}

function framed(fact: Data, frames: number[][]) {
  const run = sample("framed", { frames });
  return { timing: run.timing, property: fact.input, frames: run.frames };
}

export function snapFling(fact: Data, rule: Data) {
  checkProvider(fact, rule);
  const layout = layoutOf(fact, rule);
  const { frames, ...start } = approach(fact, rule, layout);
  const distance = start.distance;
  if (distance !== 0) {
    const spec = specOf(fact, rule.snapSpec, rule.snap);
    return springFrames(
      fact,
      spec,
      rule.threshold,
      { ...start, whole: rule.whole, distance, frameMs: layout.frameMs },
      frames,
    );
  }
  return framed(fact, frames);
}

function factsOf(fact: Data, needsAnchors: boolean) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.values?.from === undefined) gap("startedValues");
  if (needsAnchors && !Array.isArray(fact.anchors)) gap("anchoredLayout");
  if (fact.frameMs === undefined || fact.density === undefined) gap("snapFrames");
  const number = (value: unknown, name: string) => numberOf(fact.platform, value, name);
  return {
    from: number(fact.values.from, "from"),
    velocity: number(fact.velocity, "velocity"),
    anchors: needsAnchors ? fact.anchors.map((anchor: unknown) => number(anchor, "anchors")) : [],
    density: number(fact.density, "density"),
    frameMs: number(fact.frameMs, "frameMs"),
  };
}

/** The way to `to` by the snap spec: a spring takes the speed and stops at the target, a spec of
 * its own length does not take it. */
function snapped(fact: Data, spec: Data, threshold: number, box: Data, to: number | undefined) {
  if (to === box.from) return framed(fact, [[0, box.from]]);
  const { timing } = timingOf(fact.platform, spec);
  if (timing.easing?.kind !== "spring")
    return { timing: { ...timing, fill: "both" }, property: fact.input, from: box.from, to };
  const frames = [[0, box.from]];
  return springFrames(
    fact,
    spec,
    threshold,
    {
      ms: 0,
      place: box.from,
      speed: box.velocity,
      distance: Number(to) - box.from,
      frameMs: box.frameMs,
    },
    frames,
  );
}

/** The fling of AnchoredDraggableDefaults. */
export function anchoredFling(fact: Data, rule: Data) {
  const box = factsOf(fact, true);
  const spec = specOf(fact, rule.snapSpec, rule.snap);
  const given = fact.arguments?.[rule.positional];
  const to = sample("anchor", {
    ...box,
    velocity: observedNumber(box.velocity),
    density: observedNumber(box.density),
    minFlingDp: rule.minFlingDp,
    half: rule.half,
    custom: given !== undefined && given !== rule.positionalDefault,
  });
  if (to === "custom")
    gap(
      "A positional threshold of the application decides where the box goes",
      given?.type ?? given,
    );
  return snapped(fact, spec, rule.threshold, box, to ?? undefined);
}

/** animateToWithDecay: the decay to the target when it reaches it, the snap spec otherwise. */
export function decaysTo(fact: Data, rule: Data) {
  const box = factsOf(fact, false);
  if (fact.values.to === undefined) gap("startedValues");
  const to = numberOf(fact.platform, fact.values.to, "to");
  const snap = () => snapped(fact, specOf(fact, rule.snapSpec, rule.snap), rule.threshold, box, to);
  if (to === box.from || box.velocity === 0 || box.velocity * (to - box.from) < 0) return snap();
  const spec = specOf(fact, rule.decaySpec, rule.decay);
  const decay = timingOf(fact.platform, {
    ...spec,
    arguments: { ...spec.arguments, [rule.velocity]: box.velocity },
  });
  if (decay.distance === undefined) gap("The spec of a fling is not a decay", spec.type);
  if (Math.abs(decay.distance) < Math.abs(to - box.from)) return snap();
  const run = motion(
    { solve: { sample: "decayTo" } },
    {
      from: box.from,
      to,
      frameMs: box.frameMs,
      decay: { distance: decay.distance, timing: decay.timing },
    },
  );
  return { timing: run.timing, property: fact.input, frames: run.frames };
}
