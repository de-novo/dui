type Data = Record<string, any>;
import { physics } from "./rust.mts";
// A step of 1/120 second of UIKit's physics: the speeds, the places, and the stops on the way
// (docs/en/platform-inventory.md says how this was measured).
import { moved } from "./body-impact.mts";
import { gap } from "./motion-table.mts";

export const STEP = 1 / 120;
/** How often the pushes of all contacts and attachments are found again. */
const TURNS = 8;
/** How often what lies in each other is pushed apart, in a step and where an item is stopped. */
const LYING = 3;
const STOPPED = 20;
/** How often one contact stops its items in a step. */
const STOPS = 8;

function solved(presses: any) {
  for (let count = 0; count < TURNS; count++) presses.forEach(({ turn }: Data) => turn());
  presses.forEach(({ done }: Data) => done());
}

function pushed(most: any, pushes: any) {
  for (let count = 0; count < most; count++)
    if (!pushes.map((push: any) => push()).includes(false)) return;
}

/** The first contact that stops an item before the end of the step, and when. */
function firstStop(contacts: any, { seen, done }: Data) {
  const from = ({ bodies }: Data) => Math.max(0, ...bodies.map((body: any) => done.get(body) ?? 0));
  const times = contacts
    .filter((contact: any) => contact.stops && (seen.get(contact) ?? 0) < STOPS)
    .map((contact: any) => ({
      contact,
      at: contact.timeTo({ seconds: STEP, from: from(contact) }),
    }))
    .filter(({ at }: Data) => at !== undefined);
  return times.reduce(
    (first: any, one: any) => (first && first.at <= one.at ? first : one),
    undefined,
  );
}

/** Stops the items of a contact where they are at that time, with what else they touch there, and
 * lets them move on for the rest of the step. */
function stop({ contact, at }: Data, contacts: any, done: any) {
  const held = new Set(contact.bodies);
  held.forEach((body: any) => moved(body, (at - 1) * STEP));
  const beside = contacts.filter((one: any) => {
    if (
      one === contact ||
      !one.stops ||
      !one.bodies.some((body: any) => contact.bodies.includes(body)) ||
      one.bodies.some((body: any) => (done.get(body) ?? 0) > at)
    )
      return false;
    const others = one.bodies.filter((body: any) => !held.has(body));
    others.forEach((body: any) => moved(body, (at - 1) * STEP));
    const touched = one.touches();
    others.forEach((body: any) => (touched ? held.add(body) : moved(body, (1 - at) * STEP)));
    return touched;
  });
  const all = [contact, ...beside];
  pushed(
    STOPPED,
    all.map(({ stopped }: Data) => stopped),
  );
  solved(all.map(({ impact }: Data) => impact()));
  for (const body of held) {
    moved(body, (1 - at) * STEP);
    done.set(body, at);
  }
}

/** Where more than two contacts hang together, the order in which UIKit solves them counts, and was
 * measured only for one pair of moving items among them. */
function crowded(touched: any) {
  const heaps = touched.reduce((all: any[], contact: any) => {
    const near = all.filter((heap: any) =>
      heap.some(({ bodies }: Data) => bodies.some((body: any) => contact.bodies.includes(body))),
    );
    return [...all.filter((heap: any) => !near.includes(heap)), [...near.flat(), contact]];
  }, []);
  return heaps.some(
    (heap: any) =>
      heap.length > 2 && heap.filter(({ bodies }: Data) => bodies.length > 1).length > 1,
  );
}

export function step({ world, forces, joints, contacts }: Data) {
  const moving = world.filter((body: any) => !body.anchored && !body.group);
  forces.forEach((force: any) => force());
  for (const body of moving) {
    const [x, y, spin] = physics.body_drag(
      body.speed.x,
      body.speed.y,
      body.spin,
      body.resistance,
      body.angularResistance,
      Number(!!body.turns),
      STEP,
    );
    Object.assign(body.speed, { x, y });
    body.spin = spin;
  }
  const presses = contacts.map((contact: any) => ({ contact, begun: contact.begin() }));
  if (
    crowded(presses.filter(({ begun }: Data) => begun.length).map(({ contact }: Data) => contact))
  )
    gap("stackedContact");
  solved([
    ...joints.flatMap(({ begin }: Data) => begin(STEP)),
    ...presses.flatMap(({ begun }: Data) => begun),
  ]);
  moving.forEach((body: any) => moved(body, STEP));
  pushed(LYING, [
    ...contacts.map(({ lying }: Data) => lying),
    ...joints.map(({ settle }: Data) => settle),
  ]);
  const [seen, done] = [new Map(), new Map()];
  for (
    let next = firstStop(contacts, { seen, done });
    next;
    next = firstStop(contacts, { seen, done })
  ) {
    seen.set(next.contact, (seen.get(next.contact) ?? 0) + 1);
    stop(next, contacts, done);
  }
}
