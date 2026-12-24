// Items that UIKit's physics move (`UIDynamicAnimator`): the places they take, as keyframes
// (source model §9). The laws and constants were measured with scripts/platforms/uikit-motion-host,
// and snapping with scripts/platforms/uikit-simulator-host.
//
// A fact with `motion: "bodies"` has the `items` with `center`, `size` and maybe `id`, the
// `behaviors` as calls, each with the places of its `items` in that list, the `item` that the
// element is, and for a movement that never rests the `seconds` to show. Its `changes` are what
// the application does while the animator runs, each `at` so many seconds: `removes` names places
// in the list of behaviors or is `all`, and `item` puts that item at its `center` and `angle`.
import { groupShape, shapeOf } from "./body-shapes.mjs";
import { step, STEP } from "./body-step.mjs";
import { attachment, contactsOf } from "./motion-contacts.mjs";
import { gap, numberOf, own, ruleOf } from "./motion-table.mjs";
import { thinned } from "./motion-thin.mjs";
import { partTrack } from "./motion-tracks.mjs";

const LONGEST = 20;
/** What a force of 1 does to an item of 100 × 100 points in a second. */
const UNIT = 100;
const GRAVITY = 1000;
/** Points and degrees that no one sees. */
const SEEN = 0.05;

// An item keeps these values where no `UIDynamicItemBehavior` sets them.
const MATTER = { density: 1, elasticity: 0.2, friction: 0.2, resistance: 0.1, angularResistance: 0.1, charge: 0 };

/** The item at its centre of mass. */
const placed = (x, y, shape) => ({ x: x - shape.middle[0], y: y - shape.middle[1], angle: 0, shape, speed: { x: 0, y: 0 }, spin: 0, turns: true, ...MATTER });

function bodyOf({ center, size, shape, path }) {
  if (![center?.x, center?.y, size?.width, size?.height].every(Number.isFinite)) gap("The place or size of the item is not known");
  return Object.assign(placed(center.x, center.y, shapeOf({ size, shape, path })), { size: [size.width, size.height] });
}

/** The items of an animator. One with `members` moves the items at those places. */
function bodiesOf(items) {
  const single = items.map((item) => (item.members ? undefined : bodyOf(item)));
  return items.map(({ members }, index) => {
    if (!members) return single[index];
    const held = members.map((place) => single[place] ?? gap("The items of the group are not known"));
    const from = members.map((place, member) => ({ ...items[place].center, size: items[place].size, shape: held[member].shape }));
    const { x, y, shape } = groupShape(from);
    const group = Object.assign(placed(x, y, shape), { members });
    held.forEach((body, member) => Object.assign(body, { group, away: [from[member].x - x, from[member].y - y] }));
    return group;
  });
}

const turned = ([x, y], angle) => [x * Math.cos(angle) - y * Math.sin(angle), x * Math.sin(angle) + y * Math.cos(angle)];

/** How an item has turned. UIKit turns a group in steps of 1/5000. */
const angleOf = ({ angle, members }) => (members ? Math.round(angle * 5000) / 5000 : angle);

/** Where the middle of an item is. UIKit puts a group at whole points. */
function middleOf({ x, y, angle, shape, group, away, members }) {
  if (group) return turned(away, angleOf(group)).map((part, axis) => middleOf(group)[axis] + part);
  const middle = turned(shape.middle, angle).map((part, axis) => [x, y][axis] + part);
  return members ? middle.map(Math.round) : middle;
}

const placesOf = ({ world }) => world.map((body) => [...middleOf(body), angleOf(body.group ?? body)]);

/** A point given from the middle of the item, from its centre of mass. */
const fromMass = ({ shape: { middle } }, { horizontal = 0, vertical = 0 } = {}) => ({ horizontal: horizontal + middle[0], vertical: vertical + middle[1] });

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
  }
}

function thrown(items, given) {
  for (const body of items) {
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
  springField: ({ strength, toward, share, body }) => toward.map((part) => (UNIT * strength * share * part) / body.mass),
  // UIKit divides this one by the mass twice.
  vortexField: ({ strength, toward: [x, y], share, body }) => [y, -x].map((part) => (UNIT * strength * share * part) / body.mass ** 2),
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
    const toward = middleOf(body).map((at, axis) => middle[axis] - at);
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

/** The springs of an item that snaps: two at its top left and two at its bottom right corner, which
 * at rest lead 50 points outwards. */
const SNAP = { length: 50, frequency: 4 };
function snapped(item, { snapPoint, snapTo = snapPoint, snapToPoint = snapTo, damping = 0.5 }) {
  const [x, y] = pairOf(snapToPoint, "snapPoint");
  const [half, tall] = item.size.map((side) => side / 2);
  return [-1, 1].flatMap((end) =>
    [[SNAP.length, 0], [0, SNAP.length]].map(([across, down]) => {
      const anchor = { x: x + end * (half + across), y: y + end * (tall + down) };
      return attachment({ item, anchor, offset: fromMass(item, { horizontal: end * half, vertical: end * tall }), ...SNAP, damping });
    }),
  );
}

/** What each behavior adds to the world: `before` the start, and `forces`, `joints` and
 * what is `touching` in every step. */
const LAWS = {
  matter: () => ({}),
  gravity: ({ given, items }) => {
    const [x, y] = wayOf(given, "gravityDirection", [0, 1]);
    items.forEach((body) => Object.assign(body, { falls: true }));
    return { forces: [() => items.forEach(({ speed }) => Object.assign(speed, { x: speed.x + GRAVITY * x * STEP, y: speed.y + GRAVITY * y * STEP }))] };
  },
  push: ({ given, items }) => {
    if (given.active === false) return {};
    const way = wayOf(given, "pushDirection", [0, 0]);
    const all = (seconds) => () => items.forEach((body) => pushed(body, way, given.targetOffsetFromCenter && fromMass(body, given.targetOffsetFromCenter), seconds));
    return String(given.mode).endsWith("instantaneous") ? { before: all(1) } : { forces: [all(STEP)] };
  },
  attachment: ({ given, items: [item], world }) => {
    const other = given.attachedTo === undefined ? undefined : world[given.attachedTo] ?? gap("The other item is not known");
    const anchor = other ? undefined : given.attachedToAnchor && Object.fromEntries(pairOf(given.attachedToAnchor, "attachedToAnchor").map((at, axis) => ["xy"[axis], at]));
    if (!other && !anchor) gap("The anchor of the attachment is not known");
    const { offsetFromCenter: offset, length, frequency, damping } = given;
    return { joints: [attachment({ item, other, anchor, offset: fromMass(item, offset), length, frequency, damping })] };
  },
  snap: ({ given, items: [item] }) => ({ joints: snapped(item, given) }),
  field: ({ given, items, rule }) => {
    const force = fieldForce(rule, given);
    return { forces: [() => items.forEach(force)] };
  },
  collision: ({ given, items, bounds }) => {
    const mode = String(given.collisionMode ?? "everything").replace(/^.*\./, "");
    const lines = mode === "items" ? [] : boundaries(given, bounds);
    return { touching: [{ items, lines, between: mode !== "boundaries" }] };
  },
};

function worldOf({ platform, items, behaviors = [], bounds }) {
  if (!Array.isArray(items) || !items.length) gap("The items of the animator are not known");
  const world = bodiesOf(items);
  const free = world.flatMap(({ group }, place) => (group ? [] : [place]));
  const calls = behaviors.map(({ type, arguments: given = {}, items: places }) => {
    const rule = ruleOf(platform, "behaviors", type) ?? gap("The behavior is not known", type);
    if (rule.open) gap(rule.open, type);
    for (const name of Object.keys(given)) if (!rule.reads.includes(name)) gap("An argument of the behavior is not converted", name);
    return { rule, given, items: (places ?? free).map((place) => (world[place]?.group ? gap("A behavior moves an item of a group") : world[place] ?? gap("The item of the behavior is not known"))) };
  });
  for (const { rule, given, items: moved } of calls) if (rule.law === "matter") thrown(moved, given);
  setMatter(world, calls);
  const parts = calls.map((call) => LAWS[call.rule.law]({ ...call, world, bounds }));
  const state = { world, calls, parts, ...joined(parts) };
  parts.forEach(({ before }) => before?.());
  return state;
}

/** What the items are made of, from the behaviors that say so. */
function setMatter(world, calls) {
  for (const { rule, given, items } of calls) if (rule.law === "matter") matter(items, given);
  for (const body of world) {
    body.mass = body.anchored ? Infinity : (body.density * body.shape.area) / UNIT ** 2;
    body.inertia = body.anchored || !body.turns ? Infinity : body.mass * body.shape.spread;
    if (body.anchored) Object.assign(body, { speed: { x: 0, y: 0 }, spin: 0 });
  }
}

function joined(parts) {
  const all = (name) => parts.flatMap((part) => part[name] ?? []);
  return { forces: all("forces"), joints: all("joints"), contacts: contactsOf(all("touching")) };
}

/** The animator goes on without some of its behaviors. An item keeps its speed, and is again made of
 * what the others say. */
function without(state, removes) {
  const stays = (_, index) => removes !== "all" && !removes.includes(index);
  const [calls, parts] = [state.calls.map((call, index) => (stays(call, index) ? call : undefined)), state.parts.map((part, index) => (stays(part, index) ? part : {}))];
  const left = calls.filter(Boolean);
  state.world.forEach((body) => (body.falls = left.some(({ rule, items }) => rule.law === "gravity" && items.includes(body))));
  const holds = (body) => left.some(({ items }) => items.includes(body));
  state.world.filter((body) => !holds(body)).forEach((body) => Object.assign(body, { speed: { x: 0, y: 0 }, spin: 0 }));
  state.world.forEach((body) => Object.assign(body, { ...MATTER, turns: true, anchored: false }));
  setMatter(state.world, left);
  Object.assign(state, { calls, parts }, joined(parts));
}

/** The application has put an item somewhere else and told the animator. */
function putAt(state, { item, center, angle }) {
  const body = state.world[item] ?? gap("The item of the element is not known");
  if (body.group || body.members) gap("A behavior moves an item of a group");
  if (angle !== undefined) body.angle = (angle * Math.PI) / 180;
  if (center) [body.x, body.y] = [center.x, center.y].map((at, axis) => at - turned(body.shape.middle, body.angle)[axis]);
}

/** The places of every item after each step of 1/120 second: `[x, y, angle]`. */
export function bodyPlaces(fact, steps) {
  const state = worldOf(fact);
  const places = [placesOf(state)];
  const changes = (fact.changes ?? []).map(({ at, ...change }) => ({ ...change, step: Math.max(Math.round(at / STEP) - 1, 0) }));
  for (let count = 0; count < steps; count++) {
    for (const change of changes.filter((one) => one.step === count)) {
      if (change.removes) without(state, change.removes);
      else putAt(state, change);
    }
    step(state);
    places.push(placesOf(state));
  }
  return places;
}

/** The movement of the element among the items. */
export function bodyMotion(fact) {
  const { platform, item = 0, seconds, trigger } = fact;
  const steps = Math.round((seconds ?? LONGEST) / STEP);
  const all = bodyPlaces(fact, steps).map((places) => places[item] ?? gap("The item of the element is not known"));
  const last = all.at(-1);
  const rests = all.findLastIndex((place) => place.some((value, axis) => Math.abs(value - last[axis]) > SEEN / 10)) + 1;
  if (seconds === undefined && rests > steps - 1 / STEP) gap("endlessMovement");
  const places = all.slice(0, seconds === undefined ? Math.max(rests, 1) + 1 : undefined);
  const rows = places.map(([x, y, angle], index) => [index / (places.length - 1), x - all[0][0], y - all[0][1], (angle * 180) / Math.PI]);
  const kept = thinned(rows, SEEN);
  const frames = (value) => kept.map((row) => ({ offset: row[0], value: value(row) }));
  const tracks = [partTrack(platform, { part: "translate" }, frames(([, x, y]) => ({ x, y })), "px")];
  if (rows.some(([, , , angle]) => Math.abs(angle) > SEEN)) tracks.push(partTrack(platform, { part: "rotate" }, frames(([, , , angle]) => angle)));
  return [{ trigger, timing: { durationMs: (places.length - 1) * STEP * 1000, fill: "both" }, tracks }];
}
