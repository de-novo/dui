// Android animated vectors. Source nodes and the animation callback stay on
// the host. The plan refers to targets by index and to node identities by slot.
import { gap, isRecord, motion, prepare } from "./motion-table.mjs";

export function colorOf(value) {
  if (Array.isArray(value) && value.length === 4) return value;
  return prepare("color", typeof value === "string" ? value : null) ?? gap("The color of the animator is not known", value);
}

// JSON would collapse an infinite clock or a NaN endpoint to null.
const observed = (v) => typeof v === "number" && !Number.isFinite(v) ? { nonFinite: String(v) } : v;
function resource({ type, arguments: given = {}, children }) {
  const fields = Object.entries(given).map(([k, v]) => [k, observed(v)]);
  return { type, arguments: Object.fromEntries(fields), children: children?.map(resource) };
}

function base(values = {}) {
  const keys = ["rotation", "scaleX", "scaleY", "translateX", "translateY"];
  return Object.fromEntries(keys.filter((key) => values[key] != null).map((key) => [key, Number(values[key])]));
}

export function vectorMotion(fact, options, animate) {
  if (!Array.isArray(fact.targets) || !isRecord(fact.nodes)) gap("vectorNodes");
  const { platform, from, resources } = fact;
  const targets = fact.targets.map(({ name, animation }) => ({ name, animation: resource(animation) }));
  const nodes = Object.fromEntries(targets.filter(({ name }) => Object.hasOwn(fact.nodes, name) && fact.nodes[name]).map(({ name }) => {
    const { type, values } = fact.nodes[name];
    return [name, { type, values }];
  }));
  const plan = motion({ assemble: "vector" }, { platform, targets, nodes, resources });
  const ids = new Map();
  const converted = plan.map(({ target, key, color, call }) => {
    const node = fact.nodes[targets[target].name];
    if (!ids.has(node.id)) ids.set(node.id, ids.size);
    const times = call.spec.arguments;
    for (const k of ["duration", "repeatCount", "startOffset"]) if (times[k]?.nonFinite) times[k] = Number(times[k].nonFinite);
    for (const k of ["from", "to"]) if (call.values[k]?.nonFinite) call.values[k] = Number(call.values[k].nonFinite);
    const [animation] = animate({ platform, from, motion: "animate", ...call }, options);
    return { node, key, color, animation };
  });
  const items = converted.map(({ node, key, color, animation: { timing, tracks } }) => ({
    node: ids.get(node.id), key, color, timing,
    ...(tracks[0]?.part ? { track: tracks[0], base: base(node.values) } : {}),
  }));
  const order = motion({ assemble: "parts" }, { items, reverse: !!fact.reversed });
  return order.map(({ index, delayMs, direction, tracks, interpolation }) => {
    const { node, animation } = converted[index];
    const placed = { ...animation, node: node.id, ...(fact.trigger ? { trigger: fact.trigger } : {}) };
    if (tracks) placed.tracks = tracks;
    if (interpolation) placed.tracks = placed.tracks.map((track) => ({ ...track, interpolation }));
    if (fact.reversed) placed.timing = { ...animation.timing, delayMs, direction };
    return placed;
  });
}
