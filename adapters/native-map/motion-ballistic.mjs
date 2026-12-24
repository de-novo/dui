// Where the content of a Flutter scroll view goes once the finger lets go (source model §9): the
// simulation that the physics of the view makes from the place and the speed, as
// `createBallisticSimulation` of each physics says, held within the edges where the physics
// stops the content there. The fact has the place in `values.from`, the speed of the scroll
// position as the finger lets go (the negated speed of the drag for a view that grows down) in
// `velocity`, the `extents` of the scroll view, its `viewport`, and the `pixelRatio` and
// `refreshRate` of the screen.
// Measured with scripts/platforms/flutter-host/test/physics_test.dart.
import { gap, isNode, numberOf, own } from "./motion-table.mjs";
import { simulated } from "./motion-simulations.mjs";
import { timingOf } from "./motion-timing.mjs";

const call = (type, given) => ({ type, arguments: given });

/** The physics that a view of the platform has without one of its own (ScrollConfiguration). */
const PLATFORM_PHYSICS = { android: "ClampingScrollPhysics", fuchsia: "ClampingScrollPhysics", linux: "ClampingScrollPhysics", windows: "ClampingScrollPhysics", iOS: "BouncingScrollPhysics", macOS: "BouncingScrollPhysics" };

/** The speed under which a fling does not start, and the distance that counts as none, for the
 * pixels of the screen (ScrollPhysics.toleranceFor), and the frame of the screen in seconds: the
 * controller of the movement tests at each frame whether it is done and stops there. */
const toleranceOf = (ratio, refreshRate) => ({ velocity: 1 / (0.05 * ratio), distance: 1 / ratio, frame: 1 / refreshRate });

/** The share of the way a curve has done at `share` of the time. */
function eased(easing, share) {
  if (!easing || easing.kind === "linear") return share;
  if (easing.kind === "power") return share ** easing.exponent;
  if (easing.kind === "flipped") return 1 - eased(easing.easing, 1 - share);
  return gap("The curve of the fling is not one the edge can be found on", easing.kind);
}

/** The share of the time at which a rising curve has done `way` of its way. */
function shareFor(easing, way) {
  let [low, high] = [0, 1];
  for (let step = 0; step < 60; step++) {
    const middle = (low + high) / 2;
    if (eased(easing, middle) < way) low = middle;
    else high = middle;
  }
  return high;
}

const still = (fact, place) => ({ timing: { durationMs: 0, fill: "both" }, property: fact.input, from: place, to: place });

/** A spring of the physics that takes the content from `start` to `end`. */
function springBack(fact, { spring, tolerance }, start, end, velocity) {
  const { timing, frames } = simulated(fact.platform, call("SpringSimulation", { spring, start, end, velocity, tolerance }));
  return { timing: { ...timing, fill: "both" }, property: fact.input, frames };
}

const KINDS = {
  /** Android's physics: a spring back from past an edge; otherwise a fling that stops at the edge. */
  clamping(fact, { place, velocity, low, high, tolerance, spring }) {
    if (place < low || place > high) return springBack(fact, { spring, tolerance }, place, place < low ? low : high, place < low ? Math.max(0, velocity) : Math.min(0, velocity));
    if (Math.abs(velocity) < tolerance.velocity || (velocity > 0 && place >= high) || (velocity < 0 && place <= low)) return still(fact, place);
    const { timing, distance } = timingOf(fact.platform, call("ClampingScrollSimulation", { position: place, velocity }));
    const bound = velocity > 0 ? high : low;
    const reaches = Math.abs(distance) > Math.abs(bound - place);
    const run = { timing: { ...timing, fill: "both" }, property: fact.input, from: place, to: place + distance };
    return reaches ? { ...run, timing: { ...run.timing, iterations: shareFor(timing.easing, (bound - place) / distance) } } : run;
  },
  /** Apple's physics: friction, and a spring at or past an edge; let go past an edge without
   * speed, a spring that decays by half each 70 ms (the rubber band of BouncingScrollPhysics). */
  bouncing(fact, { place, velocity, low, high, tolerance, spring, rubberBand, given }) {
    const stationary = Math.abs(velocity) < tolerance.velocity;
    if (stationary && place >= low && place <= high) return still(fact, place);
    if (stationary) spring = rubberBand ?? gap("The spring of the physics past its edges is not known");
    const rate = own(given, "decelerationRate") ?? "ScrollDecelerationRate.normal";
    const constantDeceleration = own({ "ScrollDecelerationRate.normal": 0, "ScrollDecelerationRate.fast": 1400 }, rate) ?? gap("The deceleration rate is not known", rate);
    const simulation = call("BouncingScrollSimulation", { position: place, velocity, leadingExtent: low, trailingExtent: high, spring, constantDeceleration, tolerance });
    const { timing, frames } = simulated(fact.platform, simulation);
    return { timing: { ...timing, fill: "both" }, property: fact.input, frames };
  },
  /** A page view: a spring to the page that the place and the speed choose. */
  page(fact, { place, velocity, tolerance, spring, viewport }) {
    const pages = place / viewport + (velocity < -tolerance.velocity ? -0.5 : velocity > tolerance.velocity ? 0.5 : 0);
    const target = Math.round(pages) * viewport;
    return target === place ? still(fact, place) : springBack(fact, { spring, tolerance }, place, target, velocity);
  },
  none: (fact, { place }) => still(fact, place),
};

/** The physics a rule names: its own, that of its parent, or that of the platform. */
function physicsOf(fact, rule) {
  const given = rule.ballistic === "parent" ? fact.arguments?.[rule.reads] : { type: fact.call, arguments: fact.arguments };
  if (isNode(given)) return given;
  const platform = fact.targetPlatform ?? gap("The platform the application runs on chooses the physics of its scroll views");
  return { type: PLATFORM_PHYSICS[platform] ?? gap("The physics of the platform is not known", platform) };
}

/** The movement of the content after a fling: `{ timing, property, from, to }` or with `frames`. */
export function ballistic(fact, rule, rules) {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.values?.from === undefined) gap("startedValues");
  const [low, high] = fact.extents ?? gap("The scroll extents of the view are a fact of its layout");
  const ratio = fact.pixelRatio ?? gap("The pixels of the screen decide how slow a fling may be and still move");
  const refreshRate = fact.refreshRate ?? gap("The frames of the screen decide where the content stops (Display.refreshRate)");
  const physics = physicsOf(fact, rule);
  const found = rules(physics.type);
  if (found.ballistic === "parent") return ballistic({ ...fact, call: physics.type, arguments: physics.arguments }, found, rules);
  if (rule.ballistic === "parent" && physics.type === fact.call) gap("The physics is not known", physics.type);
  const kind = own(KINDS, found.ballistic) ?? gap("The physics is not known", physics.type);
  const number = (value, what) => numberOf(fact.platform, value, what);
  return kind(fact, {
    place: number(fact.values.from, "from"),
    velocity: number(fact.velocity, "velocity"),
    low: number(low, "minScrollExtent"),
    high: number(high, "maxScrollExtent"),
    viewport: fact.viewport,
    tolerance: toleranceOf(number(ratio, "devicePixelRatio"), number(refreshRate, "refreshRate")),
    spring: found.spring,
    rubberBand: found.rubberBand,
    given: physics.arguments ?? {},
  });
}
