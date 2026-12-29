// Keep the actual gesture, SDK spring and easing handles at the host boundary.
// Rust chooses the leg and samples the path; timing callbacks run only on demand.
import {
  argumentsOf,
  gap,
  isNode,
  isRecord,
  motion,
  MotionGap,
  numberOf,
  observedNumber,
  own,
  ruleOf,
} from "./motion-table.mts";
import { timingOf } from "./motion-timing.mts";
import { glowMotion, stretchMotion } from "./motion-solvers.mts";
import { partTrack } from "./motion-tracks.mts";
type Data = Record<string, any>;
type ReturnClock = (shown: number, goal: number) => Data;
export const isSimulation = (platform: string, call: Data) =>
  isNode(call) && !!ruleOf(platform, "simulations", call.type);

function toleranceOf(platform: string, tolerance: Data) {
  if (!isRecord(tolerance)) return;
  const read = (name: string) => numberOf(platform, tolerance[name], name);
  return {
    distance: read("distance"),
    velocity: read("velocity"),
    frame: tolerance.frame === undefined ? undefined : read("frame"),
  };
}

// A bounce that stops before an edge does not need a spring. Deliver a
// missing spring's diagnostic only if the solver reaches the return leg.
function springOf(platform: string, spec: Data) {
  try {
    const { easing } = timingOf(platform, spec).timing;
    return { spring: easing };
  } catch (error) {
    if (error instanceof MotionGap) return { springError: error.message };
    throw error;
  }
}

export function movementOf(platform: string, call: Data): Data {
  const name = isNode(call) ? call.type : undefined;
  const rule =
    (name && ruleOf(platform, "simulations", name)) || gap("The simulation is not known", name);
  const values = argumentsOf(rule, call.arguments);
  const kind = rule.movement;
  const tolerance = toleranceOf(platform, values.tolerance);
  const read = (field: string) => {
    if (values[field] === "-infinite") return "-infinite";
    const value = numberOf(platform, values[field], field);
    return value === Infinity ? "infinite" : value;
  };
  if (kind === "clamped")
    return {
      kind,
      inner: movementOf(platform, values.simulation),
      xMin: read("xMin"),
      xMax: read("xMax"),
    };
  if (kind === "spring")
    return {
      kind,
      tolerance,
      start: read("start"),
      end: read("end"),
      velocity: read("velocity"),
      ...springOf(platform, values.spring),
    };
  const path: Data = { kind, tolerance, position: read("position"), velocity: read("velocity") };
  if (kind === "bouncing") {
    path.leadingExtent = read("leadingExtent");
    path.trailingExtent = read("trailingExtent");
    Object.assign(path, springOf(platform, values.spring));
  }
  // Drag is irrelevant to a release that already starts past an edge.
  return {
    ...path,
    platform,
    drag: values.drag,
    constantDeceleration: values.constantDeceleration,
  };
}

export const simulated = (platform: string, call: Data) =>
  motion({ solve: { sample: "simulate" } }, movementOf(platform, call));

export function pulledBarMotion(platform: string, rule: Data, given: Data, fact: Data) {
  const values = argumentsOf(rule, given);
  const effects = own(rule.pulled, fact.role) ?? gap("The part of the bar is not known", fact.role);
  const modes = values[rule.modes];
  if (modes === false) return [];
  if (!isRecord(fact.spec)) gap("How the scroller comes back is known only in playback");
  const path = movementOf(platform, fact.spec);
  const runs = motion(
    { solve: { sample: "bar" } },
    {
      path,
      modes,
      effects,
      extent: fact.extent,
      container: fact.sizes?.container?.width,
      content: fact.sizes?.content?.width,
    },
  );
  return runs.map((run: Data) => ({ trigger: fact.trigger ?? { kind: "gesture" }, ...run }));
}

function effects(key: string, value: Data | null | undefined) {
  const seen = new Set();
  const chain = [];
  while (key && value !== undefined) {
    if (value === null || !isNode(value) || seen.has(value)) {
      chain.push(value === null ? null : false);
      break;
    }
    seen.add(value);
    chain.push(value.type);
    value = value.arguments?.[key];
  }
  return chain;
}

export function overscrollMotion(
  platform: string,
  rule: Data,
  given: Data,
  { impact, apiLevel, trigger }: Data,
) {
  const values = argumentsOf(rule, given);
  const plan = motion(
    { scroll: "overscroll" },
    {
      rule,
      apiLevel,
      chain: effects(rule.effect, values[rule.effect]),
      direction: values[rule.direction],
      shown: Object.fromEntries(
        Object.entries<string>(rule.shown ?? {}).map(([side, key]) => [side, values[key]]),
      ),
      impact: impact
        ? {
            side: impact.side,
            velocity: impact.velocity,
            length: impact.length,
            pulled: impact.pulled,
          }
        : undefined,
    },
  );
  if (!plan) return [];
  const { stretch, ...sample } = plan;
  if (trigger !== undefined) sample.trigger = trigger;
  return [
    stretch ? stretchMotion(stretch, sample) : glowMotion(platform, rule.glow, values, sample),
  ];
}

export function bounceMotion(platform: string, values: Data, fact: Data, backInto: ReturnClock) {
  if (fact.pinch) return pinchMotion(platform, values, fact, backInto);
  const { impact, trigger = { kind: "gesture" } } = fact;
  if (!impact) gap("The speed that the edge takes up is known only in playback");
  const { side, length, pulled, velocity, isHeld, fits } = impact;
  const {
    bounce,
    bounces,
    bouncesHorizontally,
    bouncesVertically,
    alwaysBounceHorizontal,
    alwaysBounceVertical,
  } = values;
  const plan = motion(
    { solve: { sample: "bounce" } },
    {
      side,
      length,
      pulled,
      velocity,
      isHeld,
      fits,
      bounce,
      bounces,
      bouncesHorizontally,
      bouncesVertically,
      alwaysBounceHorizontal,
      alwaysBounceVertical,
    },
  );
  if (!plan) return [];
  return [
    {
      trigger,
      timing: plan.timing,
      tracks: [partTrack(platform, { part: "translate" }, plan.frames, "px")],
    },
  ];
}

function pinchMotion(
  platform: string,
  values: Data,
  { pinch, trigger = { kind: "gesture" } }: Data,
  backInto: ReturnClock,
) {
  const { minimumZoomScale: smallest, maximumZoomScale: largest, bouncesZoom: bounces } = values;
  const { scale, drawn, isHeld } = pinch;
  const { shown, goal, frames } = motion(
    { solve: { sample: "pinch" } },
    { scale, drawn, isHeld, smallest, largest, bounces },
  );
  const timing = goal === shown ? { durationMs: 0 } : backInto(shown, goal);
  return [
    {
      trigger,
      timing: { ...timing, fill: "both" },
      tracks: [partTrack(platform, { part: "scale" }, frames)],
    },
  ];
}

const call = (type: string, args: Data) => ({ type, arguments: args });
const release = (sample: string, values: unknown) => motion({ solve: { sample } }, values);
function physicsOf(fact: Data, rule: Data): Data {
  const given =
    rule.ballistic === "parent"
      ? fact.arguments?.[rule.reads]
      : { type: fact.call, arguments: fact.arguments };
  if (isNode(given)) return given;
  const platform =
    fact.targetPlatform ??
    gap("The platform the application runs on chooses the physics of its scroll views");
  return { type: release("platformPhysics", String(platform)) };
}

/** The movement of the content after a fling: `{ timing, property, from, to }` or with `frames`. */
export function ballistic(fact: Data, rule: Data, rules: (name: string) => Data): Data {
  if (fact.velocity === undefined) gap("flingSpeed");
  if (fact.values?.from === undefined) gap("startedValues");
  const [low, high] =
    fact.extents ?? gap("The scroll extents of the view are a fact of its layout");
  const ratio =
    fact.pixelRatio ??
    gap("The pixels of the screen decide how slow a fling may be and still move");
  const refreshRate =
    fact.refreshRate ??
    gap("The frames of the screen decide where the content stops (Display.refreshRate)");
  const physics = physicsOf(fact, rule);
  const found = rules(physics.type);
  if (found.ballistic === "parent")
    return ballistic({ ...fact, call: physics.type, arguments: physics.arguments }, found, rules);
  if (rule.ballistic === "parent" && physics.type === fact.call)
    gap("The physics is not known", physics.type);
  const number = (v: unknown, name: string) => numberOf(fact.platform, v, name);
  const place = number(fact.values.from, "from"),
    velocity = number(fact.velocity, "velocity");
  const leadingExtent = number(low, "minScrollExtent"),
    trailingExtent = number(high, "maxScrollExtent");
  const plan = release("release", {
    kind: found.ballistic,
    type: physics.type,
    place: observedNumber(place),
    velocity: observedNumber(velocity),
    low: observedNumber(leadingExtent),
    high: observedNumber(trailingExtent),
    viewport: found.ballistic === "page" ? observedNumber(Number(fact.viewport)) : undefined,
    ratio: observedNumber(number(ratio, "devicePixelRatio")),
    refreshRate: observedNumber(number(refreshRate, "refreshRate")),
    rate:
      found.ballistic === "bouncing"
        ? String(own(physics.arguments, "decelerationRate") ?? "ScrollDecelerationRate.normal")
        : undefined,
  });
  const property = fact.input;
  if (plan.kind === "still")
    return { timing: { durationMs: 0, fill: "both" }, property, from: place, to: place };
  if (plan.kind === "clamp") {
    const { timing, distance } = timingOf(
      fact.platform,
      call("ClampingScrollSimulation", { position: place, velocity }),
    );
    const iterations = release("clampedEnd", {
      distance,
      place,
      bound: plan.bound,
      easing: timing.easing,
    });
    return {
      timing: { ...timing, fill: "both", ...(iterations == null ? {} : { iterations }) },
      property,
      from: place,
      to: place + distance,
    };
  }
  const { tolerance } = plan;
  const spring = plan.rubber
    ? (found.rubberBand ?? gap("The spring of the physics past its edges is not known"))
    : found.spring;
  const simulation =
    plan.kind === "spring"
      ? call("SpringSimulation", {
          spring,
          start: place,
          end: plan.end,
          velocity: plan.velocity,
          tolerance,
        })
      : call("BouncingScrollSimulation", {
          position: place,
          velocity,
          leadingExtent,
          trailingExtent,
          spring,
          constantDeceleration: plan.constantDeceleration,
          tolerance,
        });
  const { timing, frames } = simulated(fact.platform, simulation);
  return { timing: { ...timing, fill: "both" }, property, frames };
}
