// What holds the items of UIKit's physics apart or together: attachments, boundaries and other
// items. Everything here changes the speeds of the items for one step (docs/en/platform-inventory.md
// says how the constants were measured).
import { contactOf, limitsOf } from "./body-impact.mjs";
import { roundContact } from "./body-rounds.mjs";
import { SAME, sideOf } from "./body-shapes.mjs";
import { gap } from "./motion-table.mjs";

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
  let ease;
  let pulled = 0;
  const begin = (seconds) => {
    const line = lineOf(joint);
    ease = line.ease;
    const turning = 2 * Math.PI * frequency;
    // The spring of a damped oscillator, solved for the speed at the end of the step.
    const stiffness = turning ** 2 / line.ease;
    const soft = frequency ? 1 / (seconds * ((2 * damping * turning) / line.ease + seconds * stiffness)) : 0;
    const back = (line.length - length) * seconds * stiffness * soft;
    pull(line, pulled);
    const turn = () => {
      const apart = (other ? line.x * other.speed.x + line.y * other.speed.y : 0) - (line.x * item.speed.x + line.y * item.speed.y + item.spin * line.lever);
      const more = -(apart + back + soft * pulled) / (line.ease + soft);
      pull(line, more);
      pulled += more;
    };
    return [{ turn, done: () => {} }];
  };
  // A rigid attachment also puts the item back on its circle.
  const settle = () => {
    if (frequency) return true;
    const line = lineOf(joint);
    // UIKit still counts with the lever from before the step.
    const by = (line.length - length) / ease;
    item.x += (by * line.x) / item.mass;
    item.y += (by * line.y) / item.mass;
    item.angle += (by * line.lever) / item.inertia;
    if (other) {
      other.x -= (by * line.x) / other.mass;
      other.y -= (by * line.y) / other.mass;
    }
    return Math.abs(line.length - length) < SLOP;
  };
  return { begin, settle };
}

const AXES = { x: ["x", "y", 0], y: ["y", "x", 1] };
/** An item that has turned less than this (radians) still lies flat. */
const FLAT = 0.001;

/** A side of an item and what it moves towards along one axis, `sign` being the way there. */
function touching({ item, other, line, axis, sign }) {
  const [along, , index] = AXES[axis];
  const target = other ? other[along] - sign * sideOf(other, index, -sign).reach : line.at;
  return (target - item[along]) * sign - sideOf(item, index, sign).reach;
}

/** From where to where the two lie beside each other, so that they can meet along `axis`. */
function facing({ item, other, line, axis, sign }) {
  const [, across, index] = AXES[axis];
  const widthOf = (body, way) => {
    const { low, high } = sideOf(body, index, way);
    return { low: body[across] + low, high: body[across] + high };
  };
  const sides = [widthOf(item, sign), other ? widthOf(other, -sign) : line];
  const [from, to] = [Math.max(...sides.map(({ low }) => low)), Math.min(...sides.map(({ high }) => high))];
  if (to <= from - SAME) return undefined;
  // One that touches with a corner tips over it.
  if (sides.some(({ low, high }) => high - low < SAME)) gap("turnedContact");
  if (to <= from) return undefined;
  const middles = [item, ...(other ? [other] : [])].map((body) => body[across]);
  if (middles.some((middle) => middle < from - SAME || middle > to + SAME)) gap("offCenterContact");
  return [to, from];
}

/** One end of the side where they touch, with the room that a slight tilt leaves there. */
function pointAt({ item, other, axis, sign }, across, room) {
  const [along, , index] = AXES[axis];
  const edge = item[along] + sign * sideOf(item, index, sign).reach;
  const at = axis === "x" ? [edge, across] : [across, edge];
  const tilt = (body) => (body ? body.angle * (across - body[AXES[axis][1]]) * sign * (axis === "x" ? -1 : 1) : 0);
  return { at, room: room - tilt(item) + tilt(other) };
}

/** A slide pulls at the side that touches; the item stays flat while that side is wide enough. */
function checked({ item, other, axis, sign }, { press, slide, friction, bounces }) {
  if ([item, other].some((body) => body && (Math.abs(body.angle) > FLAT || Math.abs(body.spin) > SAME))) gap("turnedContact");
  // UIKit leaves some of a slide that a bounce would stop.
  if (bounces && Math.abs(slide) > SAME && Math.abs(slide) < friction * press - SAME) gap("stoppedSlide");
  const { reach, low, high } = sideOf(item, AXES[axis][2], sign);
  // `slide` is to the left of the way towards the other, which is down for one to the right.
  const forward = slide * sign * (axis === "x" ? 1 : -1) < 0;
  if (Math.abs(slide) * reach > press * (forward ? high : -low) + SAME) gap("turnedContact");
}

/** Whether an item lies across a boundary or on another item. */
const isOver = (contact) => {
  const [along] = AXES[contact.axis];
  const at = contact.other?.[along] ?? contact.line.at;
  return touching(contact) < 0 && (at - contact.item[along]) * contact.sign >= 0 && facing(contact);
};

/** How two bodies, or a body and a boundary, give a speed back and slow a slide. */
const mixed = (item, other) => ({ elasticity: Math.max(item.elasticity, other?.elasticity ?? 0), friction: Math.sqrt(item.friction * (other?.friction ?? BOUNDARY_FRICTION)) });

/** The pairs of items that may meet, each once, though more than one behavior names them. */
function pairsOf(groups) {
  const pairs = groups.filter(({ between }) => between).flatMap(({ items }) => items.flatMap((item, index) => items.slice(index + 1).map((other) => [item, other])));
  return pairs.filter(([item, other], index) => pairs.findIndex((pair) => pair.includes(item) && pair.includes(other)) === index);
}

/** Every way in which an item can meet a boundary or another item. The `groups` are what each
 * behavior names: the `items`, the boundaries `lines`, and whether the items meet each other. */
export function contactsOf(groups) {
  const walls = groups.flatMap(({ items, lines }) => items.flatMap((item) => lines.map((line) => ({ item, line }))));
  const met = [...pairsOf(groups).map(([item, other]) => ({ item, other })), ...walls];
  const isRound = ({ item, other }) => Boolean(item.shape.radius || other?.shape.radius);
  const round = met.filter(isRound).map((pair) => {
    const [ball, other] = pair.item.shape.radius ? [pair.item, pair.other] : [pair.other, pair.item];
    return roundContact({ ball, other, line: pair.line, matter: mixed(ball, other) });
  });
  return [...flatContacts(met.filter((pair) => !isRound(pair))), ...round];
}

const WAYS = ["x", "y"].flatMap((axis) => [-1, 1].map((sign) => ({ axis, sign })));

function flatContacts(met) {
  const contacts = met.map((pair) => WAYS.filter(({ axis }) => !pair.line || pair.line.axis === axis).map((way) => ({ ...pair, ...way })));
  const across = (ways, { axis }) => ways.filter((one) => one.axis !== axis);
  if (contacts.some((ways) => ways.some((contact) => isOver(contact) && across(ways, contact).every((one) => touching(one) < 0)))) gap("overlapAtStart");
  // Seen from the start, a boundary is on one side of an item only.
  return contacts.flat().filter((contact) => touching(contact) >= 0).map((contact) => {
    const { item, other, axis, sign } = contact;
    const { reach } = limitsOf(item, other);
    const normal = axis === "x" ? [sign, 0] : [0, sign];
    const nearest = () => {
      const room = touching(contact);
      const between = room < reach ? facing(contact) : [];
      return { room: between ? room : Infinity, normal, points: (between ?? []).map((across) => pointAt(contact, across, room)) };
    };
    return contactOf({ item, other, nearest, matter: mixed(item, other), check: (pushes) => checked(contact, pushes) });
  });
}
