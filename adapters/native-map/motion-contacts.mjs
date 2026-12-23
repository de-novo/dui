// What holds the items of UIKit's physics apart or together: attachments, boundaries and other
// items. Everything here changes the speeds of the items for one step (docs/en/platform-inventory.md
// says how the constants were measured).
import { gap } from "./motion-table.mjs";

/** `reach`: how far before a boundary an item touches it; `rest`: where one that would pass it
 * is stopped; `bouncing`: the speed above which it comes back. */
const WALL = { reach: 1.8, rest: 0.45 };
const BOUNCING = 100;
const SLOP = 0.5;
const BOUNDARY_FRICTION = 0.2;

const turned = ({ horizontal = 0, vertical = 0 } = {}, angle) => {
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  return [horizontal * cos - vertical * sin, horizontal * sin + vertical * cos];
};

/** A line from a point of one item to a fixed point or the middle of another item. */
function lineOf({ item, other, anchor, offset }) {
  const arm = turned(offset, item.angle);
  const end = other ?? anchor;
  const way = [end.x - item.x - arm[0], end.y - item.y - arm[1]];
  const length = Math.hypot(...way);
  // Closer than this the line has no direction, and nothing pulls.
  const [x, y] = length > SLOP ? way.map((part) => part / length) : [0, 0];
  const lever = arm[0] * y - arm[1] * x;
  return { x, y, length, lever, ease: 1 / item.mass + lever ** 2 / item.inertia + (other ? 1 / other.mass : 0) };
}

/** Keeps an item at its length from the anchor. With a frequency it does so as a spring. */
export function attachment(joint) {
  const { item, other, frequency = 0, damping = 0 } = joint;
  const length = joint.length ?? lineOf(joint).length;
  const pull = (line, impulse) => {
    item.speed.x -= (impulse * line.x) / item.mass;
    item.speed.y -= (impulse * line.y) / item.mass;
    item.spin -= (impulse * line.lever) / item.inertia;
    if (!other) return;
    other.speed.x += (impulse * line.x) / other.mass;
    other.speed.y += (impulse * line.y) / other.mass;
  };
  const hold = (seconds) => {
    const line = lineOf(joint);
    const turning = 2 * Math.PI * frequency;
    // The spring of a damped oscillator, solved for the speed at the end of the step.
    const stiffness = turning ** 2 / line.ease;
    const soft = frequency ? 1 / (seconds * ((2 * damping * turning) / line.ease + seconds * stiffness)) : 0;
    const apart = (other ? line.x * other.speed.x + line.y * other.speed.y : 0) - (line.x * item.speed.x + line.y * item.speed.y + item.spin * line.lever);
    pull(line, -(apart + (line.length - length) * seconds * stiffness * soft) / (line.ease + soft));
  };
  // A rigid attachment also puts the item back on its circle.
  const settle = () => {
    if (frequency) return;
    const line = lineOf(joint);
    const by = (line.length - length) / line.ease;
    item.x += (by * line.x) / item.mass;
    item.y += (by * line.y) / item.mass;
    item.angle += (by * line.lever) / item.inertia;
    if (!other) return;
    other.x -= (by * line.x) / other.mass;
    other.y -= (by * line.y) / other.mass;
  };
  return { hold, settle };
}

const AXES = { x: ["x", "y", "width", "height"], y: ["y", "x", "height", "width"] };

/** A side of an item and what it moves towards along one axis, `sign` being the way there. */
function touching({ item, other, line, axis, sign }) {
  const [along, , size] = AXES[axis];
  const target = other ? other[along] - (sign * other[size]) / 2 : line.at;
  return (target - item[along]) * sign - item[size] / 2;
}

/** Whether the two lie beside each other, so that they can meet along `axis`. */
function facing({ item, other, line, axis }) {
  const [, across, , breadth] = AXES[axis];
  const [low, high] = other ? [other[across] - other[breadth] / 2, other[across] + other[breadth] / 2] : [line.low, line.high];
  const [from, to] = [Math.max(low, item[across] - item[breadth] / 2), Math.min(high, item[across] + item[breadth] / 2)];
  if (to <= from) return false;
  const middles = [item, ...(other ? [other] : [])].map((body) => body[across]);
  if (middles.some((middle) => middle < from || middle > to)) gap("offCenterContact");
  return true;
}

/** Takes the speed towards each other away, or turns it around, and slows the slide. */
function meet({ item, other, axis, sign }, elasticity, friction) {
  if ([item, other].some((body) => body && (body.angle !== 0 || body.spin !== 0))) gap("turnedContact");
  const [along, across, , breadth] = AXES[axis];
  const ease = (item.anchored ? 0 : 1 / item.mass) + (other && !other.anchored ? 1 / other.mass : 0);
  const relative = (name) => item.speed[name] - (other?.speed[name] ?? 0);
  const closing = relative(along) * sign;
  if (closing <= 0 || ease === 0) return;
  const impulse = (closing + (closing > BOUNCING ? elasticity * closing : 0)) / ease;
  const slip = Math.abs(relative(across)) / ease;
  // UIKit leaves some of a slide that a bounce would stop.
  if (closing > BOUNCING && slip > 0 && slip <= friction * impulse) gap("stoppedSlide");
  const slide = Math.min(slip, friction * impulse) * Math.sign(relative(across));
  // The slide pulls at the side that touches; the item stays flat while that side is wide enough.
  if (slide && friction * item[AXES[axis][2]] > item[breadth]) gap("turnedContact");
  for (const [body, way] of [[item, -1], ...(other ? [[other, 1]] : [])]) {
    if (body.anchored) continue;
    body.speed[along] += (way * sign * impulse) / body.mass;
    body.speed[across] += (way * slide) / body.mass;
  }
}

/** Whether an item lies across a boundary or on another item. */
const isOver = (contact) => {
  const [along] = AXES[contact.axis];
  const at = contact.other?.[along] ?? contact.line.at;
  return touching(contact) < 0 && (at - contact.item[along]) * contact.sign >= 0 && facing(contact);
};

/** Items that lie on each other press on the ones below, which one pass does not settle. */
function pressed({ item, other, axis }, step) {
  for (const body of [item, other]) {
    if (!body || body.anchored) continue;
    const before = step.get(body);
    if (before && before.axis === axis && (before.other || other)) gap("stackedContact");
    step.set(body, { axis, other });
  }
}

/** Every way in which an item can meet a boundary or another item. */
export function contactsOf(items, { lines, between }) {
  const ways = ["x", "y"].flatMap((axis) => [-1, 1].map((sign) => ({ axis, sign })));
  const walls = items.flatMap((item) => lines.flatMap((line) => [-1, 1].map((sign) => ({ item, line, axis: line.axis, sign }))));
  const pairs = between ? items.flatMap((item, index) => items.slice(index + 1).flatMap((other) => ways.map((way) => ({ item, other, ...way })))) : [];
  const all = [...walls, ...pairs];
  const axes = (contact) => all.filter((one) => one.item === contact.item && one.other === contact.other && one.line === contact.line);
  if (all.some((contact) => isOver(contact) && axes(contact).filter((one) => one.axis !== contact.axis).every((one) => touching(one) < 0))) gap("overlapAtStart");
  const step = new Map();
  // Seen from the start, a boundary is on one side of an item only.
  return all.filter((contact) => touching(contact) >= 0).map((contact) => {
    const { item, other } = contact;
    const elasticity = Math.max(item.elasticity, other?.elasticity ?? 0);
    const friction = Math.sqrt(item.friction * (other?.friction ?? BOUNDARY_FRICTION));
    const reach = other ? 0 : WALL.reach;
    const met = () => meet(contact, elasticity, friction);
    return {
      hold: () => {
        if (touching(contact) >= reach || !facing(contact)) return;
        pressed(contact, step);
        met();
      },
      clear: () => step.clear(),
      // The item would pass the boundary within the step: it turns back where it reaches it.
      stop: (seconds) => {
        const along = AXES[contact.axis][0];
        const over = WALL.rest - touching(contact);
        const speed = item.speed[along] * contact.sign;
        if (other || over <= 0 || speed <= 0 || over > speed * seconds || !facing(contact)) return;
        const left = over / speed;
        for (const name of ["x", "y"]) item[name] -= item.speed[name] * left;
        met();
        for (const name of ["x", "y"]) item[name] += item.speed[name] * left;
      },
    };
  });
}
