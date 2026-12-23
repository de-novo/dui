// A step of 1/120 second of UIKit's physics: the speeds, the places, and the stops on the way
// (docs/en/platform-inventory.md says how this was measured).
import { moved } from "./body-impact.mjs";
import { gap } from "./motion-table.mjs";

export const STEP = 1 / 120;
/** How often the pushes of all contacts and attachments are found again. */
const TURNS = 8;
/** How often what lies in each other is pushed apart, in a step and where an item is stopped. */
const LYING = 3;
const STOPPED = 20;
/** How often one contact stops its items in a step. */
const STOPS = 8;

function solved(presses) {
  for (let count = 0; count < TURNS; count++) presses.forEach(({ turn }) => turn());
  presses.forEach(({ done }) => done());
}

function pushed(most, pushes) {
  for (let count = 0; count < most; count++) if (!pushes.map((push) => push()).includes(false)) return;
}

/** The first contact that stops an item before the end of the step, and when. */
function firstStop(contacts, { seen, done }) {
  const from = ({ bodies }) => Math.max(0, ...bodies.map((body) => done.get(body) ?? 0));
  const times = contacts
    .filter((contact) => contact.stops && (seen.get(contact) ?? 0) < STOPS)
    .map((contact) => ({ contact, at: contact.timeTo({ seconds: STEP, from: from(contact) }) }))
    .filter(({ at }) => at !== undefined);
  return times.reduce((first, one) => (first && first.at <= one.at ? first : one), undefined);
}

/** Stops the items of a contact where they are at that time, with what else they touch there, and
 * lets them move on for the rest of the step. */
function stop({ contact, at }, contacts, done) {
  const held = new Set(contact.bodies);
  held.forEach((body) => moved(body, (at - 1) * STEP));
  const beside = contacts.filter((one) => {
    if (one === contact || !one.stops || !one.bodies.some((body) => contact.bodies.includes(body)) || one.bodies.some((body) => (done.get(body) ?? 0) > at)) return false;
    const others = one.bodies.filter((body) => !held.has(body));
    others.forEach((body) => moved(body, (at - 1) * STEP));
    const touched = one.touches();
    others.forEach((body) => (touched ? held.add(body) : moved(body, (1 - at) * STEP)));
    return touched;
  });
  const all = [contact, ...beside];
  pushed(STOPPED, all.map(({ stopped }) => stopped));
  solved(all.map(({ impact }) => impact()));
  for (const body of held) {
    moved(body, (1 - at) * STEP);
    done.set(body, at);
  }
}

/** Where more than two contacts hang together, the order in which UIKit solves them counts, and was
 * measured only for one pair of moving items among them. */
function crowded(touched) {
  const heaps = touched.reduce((all, contact) => {
    const near = all.filter((heap) => heap.some(({ bodies }) => bodies.some((body) => contact.bodies.includes(body))));
    return [...all.filter((heap) => !near.includes(heap)), [...near.flat(), contact]];
  }, []);
  return heaps.some((heap) => heap.length > 2 && heap.filter(({ bodies }) => bodies.length > 1).length > 1);
}

export function step({ world, forces, joints, contacts }) {
  const moving = world.filter((body) => !body.anchored && !body.group);
  forces.forEach((force) => force());
  for (const body of moving) {
    const slowed = 1 / (1 + STEP * body.resistance);
    Object.assign(body.speed, { x: body.speed.x * slowed, y: body.speed.y * slowed });
    body.spin = body.turns ? body.spin / (1 + STEP * body.angularResistance) : 0;
  }
  const presses = contacts.map((contact) => ({ contact, begun: contact.begin() }));
  if (crowded(presses.filter(({ begun }) => begun.length).map(({ contact }) => contact))) gap("stackedContact");
  solved([...joints.flatMap(({ begin }) => begin(STEP)), ...presses.flatMap(({ begun }) => begun)]);
  moving.forEach((body) => moved(body, STEP));
  pushed(LYING, [...contacts.map(({ lying }) => lying), ...joints.map(({ settle }) => settle)]);
  const [seen, done] = [new Map(), new Map()];
  for (let next = firstStop(contacts, { seen, done }); next; next = firstStop(contacts, { seen, done })) {
    seen.set(next.contact, (seen.get(next.contact) ?? 0) + 1);
    stop(next, contacts, done);
  }
}
