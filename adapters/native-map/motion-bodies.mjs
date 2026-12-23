// Items that UIKit's physics move (`UIDynamicAnimator`): the places they take, as keyframes
// (source model §9). The laws and constants were measured with scripts/platforms/uikit-motion-host.
//
// A fact with `motion: "bodies"` has the `items` with `center`, `size` and maybe `id`, the
// `behaviors` as calls, each with the places of its `items` in that list, the `item` that the
// element is, and for a movement that never rests the `seconds` to show.
import { attachment, contactsOf } from "./motion-contacts.mjs";
import { gap, numberOf, own, ruleOf } from "./motion-table.mjs";
import { partTrack } from "./motion-tracks.mjs";

const STEP = 1 / 120;
const LONGEST = 20;
/** What a force of 1 does to an item of 100 × 100 points in a second. */
const UNIT = 100;
const GRAVITY = 1000;
/** Points and degrees that no one sees. */
const SEEN = 0.05;

// An item keeps these values where no `UIDynamicItemBehavior` sets them.
const MATTER = { density: 1, elasticity: 0.2, friction: 0.2, resistance: 0.1, angularResistance: 0.1, charge: 0 };

function bodyOf({ center, size }) {
  if (![center?.x, center?.y, size?.width, size?.height].every(Number.isFinite)) gap("The place or size of the item is not known");
  return { x: center.x, y: center.y, angle: 0, width: size.width, height: size.height, speed: { x: 0, y: 0 }, spin: 0, turns: true, ...MATTER };
}

/** The two numbers of a vector or point of the source. */
const pairOf = (value, what) => {
  const pair = [value?.x ?? value?.dx, value?.y ?? value?.dy];
  return pair.every(Number.isFinite) ? pair : gap("A motion value is not known", what);
};

/** A direction with its length, or an angle with a magnitude. */
function wayOf(given, name, rest) {
  if (given.angle !== undefined) return [Math.cos(given.angle), Math.sin(given.angle)].map((part) => part * (given.magnitude ?? 1));
  if (given[name] === undefined) return rest.map((part) => part * (given.magnitude ?? 1));
  const way = pairOf(given[name], name);
  return given.magnitude === undefined ? way : way.map((part) => (part * given.magnitude) / Math.hypot(...way));
}

function matter(items, given) {
  for (const body of items) {
    for (const name of Object.keys(MATTER)) if (given[name] !== undefined) body[name] = numberOf("iOS", given[name], name);
    if (given.isAnchored) body.anchored = true;
    if (given.allowsRotation === false) body.turns = false;
    const [x, y] = given.linearVelocity ? pairOf(given.linearVelocity, "linearVelocity") : [0, 0];
    body.speed.x += x;
    body.speed.y += y;
    body.spin += given.angularVelocity ?? 0;
  }
}

/** A push at a point of the item. The point does not turn with the item. */
function pushed(body, [x, y], { horizontal = 0, vertical = 0 } = {}, seconds) {
  body.speed.x += (UNIT * x * seconds) / body.mass;
  body.speed.y += (UNIT * y * seconds) / body.mass;
  body.spin += (UNIT * (horizontal * y - vertical * x) * seconds) / body.inertia;
}

/** What a field does to the speed of an item in a second. `toward` points at the middle of the
 * field, and `share` is the falloff, 1 at a distance of 100 points. */
const FIELDS = {
  linearGravityField: ({ strength, way }) => way.map((part) => UNIT * strength * part),
  radialGravityField: ({ strength, toward, share }) => toward.map((part) => UNIT * strength * share * part),
  springField: ({ strength, toward, share }) => toward.map((part) => UNIT * strength * share * part),
  vortexField: ({ strength, toward: [x, y], share }) => [UNIT * strength * share * y, -UNIT * strength * share * x],
  electricField: ({ strength, toward, share, body }) => toward.map((part) => (-UNIT * strength * share * body.charge * part) / body.mass),
  magneticField: ({ strength, share, body }) => [body.speed.y, -body.speed.x].map((part) => (strength * share * body.charge * part) / body.mass),
  dragField: ({ strength, body }) => [body.speed.x, body.speed.y].map((part) => (-strength * Math.hypot(body.speed.x, body.speed.y) * part) / (UNIT * body.mass)),
};

function fieldForce({ field, falloff = 0 }, given) {
  const [strength, away] = [given.strength ?? 1, given.falloff ?? falloff];
  const middle = given.position ? pairOf(given.position, "position") : [0, 0];
  const way = given.direction && pairOf(given.direction, "direction");
  if (given.region) gap("The region of a field is not converted");
  if (field === "velocityField") return (body) => Object.assign(body.speed, { x: UNIT * way[0], y: UNIT * way[1] });
  const law = own(FIELDS, field) ?? gap("The field is not known", field);
  return (body) => {
    const toward = [middle[0] - body.x, middle[1] - body.y];
    const distance = Math.hypot(...toward);
    const share = away ? (Math.max(distance, given.minimumRadius ?? 0) / UNIT) ** -away : 1;
    const [x, y] = law({ strength, way, share, body, toward: distance ? toward.map((part) => part / distance) : [0, 0] });
    body.speed.x += x * STEP;
    body.speed.y += y * STEP;
  };
}

/** A straight boundary that lies along one of the axes. */
function lineOf({ from, to }) {
  const [start, end] = [pairOf(from, "from"), pairOf(to, "to")];
  const axis = start[0] === end[0] ? "x" : start[1] === end[1] ? "y" : gap("A boundary that is not upright or level is not converted");
  const across = axis === "x" ? 1 : 0;
  return { axis, at: start[1 - across], low: Math.min(start[across], end[across]), high: Math.max(start[across], end[across]) };
}

function boundaries({ boundaries: given = [], translatesReferenceBoundsIntoBoundary: inside }, bounds) {
  if (!inside) return given.map(lineOf);
  if (![bounds?.width, bounds?.height].every(Number.isFinite)) gap("The size of the reference view is not known");
  // The edges of the reference view lie a point further out than boundaries of the application.
  const [x, y] = [(bounds.x ?? 0) - 1, (bounds.y ?? 0) - 1];
  const [right, bottom] = [x + bounds.width + 2, y + bounds.height + 2];
  const corners = [{ x, y }, { x: right, y }, { x: right, y: bottom }, { x, y: bottom }];
  return [...given, ...corners.map((from, index) => ({ from, to: corners[(index + 1) % 4] }))].map(lineOf);
}

/** What each behavior adds to the world: `before` the start, and `forces`, `joints` and
 * `contacts` in every step. */
const LAWS = {
  matter: () => ({}),
  gravity: ({ given, items }) => {
    const [x, y] = wayOf(given, "gravityDirection", [0, 1]);
    return { forces: [() => items.forEach(({ speed }) => Object.assign(speed, { x: speed.x + GRAVITY * x * STEP, y: speed.y + GRAVITY * y * STEP }))] };
  },
  push: ({ given, items }) => {
    if (given.active === false) return {};
    const way = wayOf(given, "pushDirection", [0, 0]);
    const all = (seconds) => () => items.forEach((body) => pushed(body, way, given.targetOffsetFromCenter, seconds));
    return String(given.mode).endsWith("instantaneous") ? { before: all(1) } : { forces: [all(STEP)] };
  },
  attachment: ({ given, items: [item], world }) => {
    const other = given.attachedTo === undefined ? undefined : world[given.attachedTo] ?? gap("The other item is not known");
    const anchor = other ? undefined : given.attachedToAnchor && Object.fromEntries(pairOf(given.attachedToAnchor, "attachedToAnchor").map((at, axis) => ["xy"[axis], at]));
    if (!other && !anchor) gap("The anchor of the attachment is not known");
    const { offsetFromCenter: offset, length, frequency, damping } = given;
    return { joints: [attachment({ item, other, anchor, offset, length, frequency, damping })] };
  },
  field: ({ given, items, rule }) => {
    const force = fieldForce(rule, given);
    return { forces: [() => items.forEach(force)] };
  },
  collision: ({ given, items, bounds }) => {
    const mode = String(given.collisionMode ?? "everything").replace(/^.*\./, "");
    const lines = mode === "items" ? [] : boundaries(given, bounds);
    return { contacts: contactsOf(items, { lines, between: mode !== "boundaries" }) };
  },
};

function worldOf({ platform, items, behaviors = [], bounds }) {
  if (!Array.isArray(items) || !items.length) gap("The items of the animator are not known");
  const world = items.map(bodyOf);
  const calls = behaviors.map(({ type, arguments: given = {}, items: places }) => {
    const rule = ruleOf(platform, "behaviors", type) ?? gap("The behavior is not known", type);
    if (rule.open) gap(rule.open, type);
    for (const name of Object.keys(given)) if (!rule.reads.includes(name)) gap("An argument of the behavior is not converted", name);
    return { rule, given, items: (places ?? items.map((_, place) => place)).map((place) => world[place] ?? gap("The item of the behavior is not known")) };
  });
  for (const { rule, given, items: moved } of calls) if (rule.law === "matter") matter(moved, given);
  for (const body of world) {
    body.mass = body.anchored ? Infinity : (body.density * body.width * body.height) / UNIT ** 2;
    body.inertia = body.anchored || !body.turns ? Infinity : (body.mass * (body.width ** 2 + body.height ** 2)) / 12;
    if (body.anchored) Object.assign(body, { speed: { x: 0, y: 0 }, spin: 0 });
  }
  const parts = calls.map((call) => LAWS[call.rule.law]({ ...call, world, bounds }));
  const all = (name) => parts.flatMap((part) => part[name] ?? []);
  all("before").forEach((start) => start());
  return { world, forces: all("forces"), joints: all("joints"), contacts: all("contacts") };
}

function step({ world, forces, joints, contacts }) {
  const moving = world.filter((body) => !body.anchored);
  forces.forEach((force) => force());
  for (const body of moving) {
    const slowed = 1 / (1 + STEP * body.resistance);
    Object.assign(body.speed, { x: body.speed.x * slowed, y: body.speed.y * slowed });
    body.spin = body.turns ? body.spin / (1 + STEP * body.angularResistance) : 0;
  }
  [...joints, ...contacts].forEach(({ hold }) => hold(STEP));
  for (const body of moving) {
    body.x += body.speed.x * STEP;
    body.y += body.speed.y * STEP;
    body.angle += body.spin * STEP;
  }
  contacts.forEach(({ stop, clear }) => (stop(STEP), clear()));
  joints.forEach(({ settle }) => settle());
}

/** The places of every item after each step of 1/120 second: `[x, y, angle]`. */
export function bodyPlaces(fact, steps) {
  const state = worldOf(fact);
  const places = [state.world.map(({ x, y, angle }) => [x, y, angle])];
  for (let count = 0; count < steps; count++) {
    step(state);
    places.push(state.world.map(({ x, y, angle }) => [x, y, angle]));
  }
  return places;
}

/** The places that straight lines between the kept ones miss by too much. */
function thinned(places) {
  const kept = [0];
  const visit = (from, to) => {
    let [far, at] = [SEEN, 0];
    for (let index = from + 1; index < to; index++) {
      const share = (index - from) / (to - from);
      const off = Math.max(...places[index].map((value, axis) => Math.abs(value - places[from][axis] - share * (places[to][axis] - places[from][axis]))));
      if (off > far) [far, at] = [off, index];
    }
    if (at) visit(from, at);
    kept.push(at || to);
    if (at) visit(at, to);
  };
  visit(0, places.length - 1);
  return [...new Set(kept)].sort((one, other) => one - other);
}

/** The movement of the element among the items. */
export function bodyMotion(fact) {
  const { platform, item = 0, seconds, trigger } = fact;
  const steps = Math.round((seconds ?? LONGEST) / STEP);
  const all = bodyPlaces(fact, steps).map((places) => places[item] ?? gap("The item of the element is not known"));
  const last = all.at(-1);
  const rests = all.findLastIndex((place) => place.some((value, axis) => Math.abs(value - last[axis]) > SEEN / 10)) + 1;
  if (seconds === undefined && rests > steps - 1 / STEP) gap("endlessMovement");
  const places = all.slice(0, seconds === undefined ? Math.max(rests, 1) + 1 : undefined).map(([x, y, angle]) => [x - all[0][0], y - all[0][1], (angle * 180) / Math.PI]);
  const kept = thinned(places);
  const frames = (value) => kept.map((index) => ({ offset: index / (places.length - 1), value: value(places[index]) }));
  const tracks = [partTrack(platform, { part: "translate" }, frames(([x, y]) => ({ x, y })), "px")];
  if (places.some(([, , angle]) => Math.abs(angle) > SEEN)) tracks.push(partTrack(platform, { part: "rotate" }, frames(([, , angle]) => angle)));
  return [{ trigger, timing: { durationMs: (places.length - 1) * STEP * 1000, fill: "both" }, tracks }];
}
