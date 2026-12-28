// Resolve the SDK's named arguments here. Only the observations relevant
// to a trajectory are sent to the numeric solver, never the application.
import { argumentsOf, gap, isNode, isRecord, motion, MotionGap, numberOf, ruleOf } from "./motion-table.mts";
import { timingOf } from "./motion-timing.mjs";

export const isSimulation = (platform, call) => isNode(call) && !!ruleOf(platform, "simulations", call.type);

function toleranceOf(platform, tolerance) {
  if (!isRecord(tolerance)) return;
  const read = (name) => numberOf(platform, tolerance[name], name);
  return { distance: read("distance"), velocity: read("velocity"), frame: tolerance.frame === undefined ? undefined : read("frame") };
}

// A bounce that stops before an edge does not need a spring. Deliver a
// missing spring's diagnostic only if the solver reaches the return leg.
function springOf(platform, spec) {
  try {
    const { easing } = timingOf(platform, spec).timing;
    return { spring: easing };
  } catch (error) {
    if (error instanceof MotionGap) return { springError: error.message };
    throw error;
  }
}

export function movementOf(platform, call) {
  const name = isNode(call) ? call.type : undefined;
  const rule = (name && ruleOf(platform, "simulations", name)) || gap("The simulation is not known", name);
  const values = argumentsOf(rule, call.arguments);
  const kind = rule.movement;
  const tolerance = toleranceOf(platform, values.tolerance);
  const read = (field) => {
    if (values[field] === "-infinite") return "-infinite";
    const value = numberOf(platform, values[field], field);
    return value === Infinity ? "infinite" : value;
  };
  if (kind === "clamped") return { kind, inner: movementOf(platform, values.simulation), xMin: read("xMin"), xMax: read("xMax") };
  if (kind === "spring") return { kind, tolerance, start: read("start"), end: read("end"), velocity: read("velocity"), ...springOf(platform, values.spring) };
  const path = { kind, tolerance, position: read("position"), velocity: read("velocity") };
  if (kind === "bouncing") {
    path.leadingExtent = read("leadingExtent");
    path.trailingExtent = read("trailingExtent");
    Object.assign(path, springOf(platform, values.spring));
  }
  // Drag is irrelevant to a release that already starts past an edge.
  return { ...path, platform, drag: values.drag, constantDeceleration: values.constantDeceleration };
}

export const simulated = (platform, call) => motion({ solve: { sample: "simulate" } }, movementOf(platform, call));
