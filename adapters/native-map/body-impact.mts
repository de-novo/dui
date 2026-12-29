type Data = Record<string, any>;
import { physics } from "./rust.mts";
// One contact between two items of UIKit's physics, or an item and a boundary: when they touch, how
// they push on each other, and how what lies in each other is pushed apart
// (docs/en/platform-inventory.md says how this was measured).

/** The speed above which an item comes back from what it meets. */
const BOUNCING = 100;
/** Boundaries and shapes other than boxes and circles touch this far before their edge. */
export const SKIN = 0.9;
/** How deep two of them may lie in each other before they are pushed apart. */
const DEPTH = 0.45;
/** How exactly UIKit looks for the moment at which they touch. */
const CLOSE = DEPTH / 4;
/** A part of the depth that one push takes away, and the depth at which it is the last one. */
const PUSHES = {
  stopped: { share: 0.75, last: 1.5 * DEPTH },
  lying: { share: 0.2, last: 3 * DEPTH },
};

export function moved(body: any, seconds: number) {
  body.x += body.speed.x * seconds;
  body.y += body.speed.y * seconds;
  body.angle += body.spin * seconds;
}

/** The room between an item and what it meets at which they touch (`reach`), at which a fast
 * item is stopped (`target`), and from which the depth counts (`skin`). `core` is how much of it
 * circles take. */
export function limitsOf(item: any, other: any) {
  const skin = item.shape.skin + (other ? other.shape.skin : SKIN);
  const round = item.shape.radius || other?.shape.radius;
  const target = round ? skin - 3 * DEPTH : Math.max(DEPTH, skin - 3 * DEPTH);
  const core = (item.shape.radius ?? 0) + (other?.shape.radius ?? 0);
  return { skin, target, core, reach: other || round ? skin : 2 * SKIN };
}

/** Between `from` and 1, where a room that shrinks evenly from `first` to `last` is `target`.
 * UIKit tries the middle before it draws the line, and takes what is close enough. */
function shareOf(from: any, [first, last]: any, target: any) {
  if (Math.abs((first + last) / 2 - target) < CLOSE) return (from + 1) / 2;
  return from + ((first - target) * (1 - from)) / (first - last);
}

/** The share of a step, not before `from`, after which `bodies` come to `target`. The way there is
 * that of the moment looked at, and is looked up again where the room is not yet that small. */
function timeOf(bodies: any, nearest: any, { target, core }: Data, { seconds, from }: Data) {
  let at = from;
  const seen = (share: number) => {
    bodies.forEach(({ body }: Data) => moved(body, (share - 1) * seconds));
    const { room, normal } = nearest();
    bodies.forEach(({ body }: Data) => moved(body, (1 - share) * seconds));
    const parting = bodies.reduce(
      (sum: any, { body, side }: Data) =>
        sum + side * (normal[0] * body.speed.x + normal[1] * body.speed.y),
      0,
    );
    return { room, end: room + parting * (1 - share) * seconds };
  };
  for (let turn = 0; turn < 20; turn++) {
    const { room, end } = seen(at);
    if (room + core <= 0) return undefined;
    if (room <= target + CLOSE) return at;
    if (end >= target - CLOSE) return undefined;
    at = shareOf(at, [room, end], target);
  }
  return undefined;
}

/** How a point of a contact moves with each of the two, how hard they are to move there, and a
 * push. Without a point they are taken as they do not turn. */
function pairAt({ item, other }: Data, at: any) {
  const bodies = [{ body: item, side: 1 }, ...(other ? [{ body: other, side: -1 }] : [])].map(
    ({ body, side }: Data) => ({ body, side, arm: at ? [at[0] - body.x, at[1] - body.y] : [0, 0] }),
  );
  const speed = ([x, y]: any) =>
    bodies.reduce(
      (sum: any, { body, side, arm }: Data) =>
        sum +
        side * physics.impact_speed(x, y, arm[0], arm[1], body.speed.x, body.speed.y, body.spin),
      0,
    );
  const ease = ([x, y]: any) =>
    bodies.reduce(
      (sum: any, { body, arm }: Data) =>
        physics.impact_ease(sum, x, y, arm[0], arm[1], body.mass, body.inertia),
      0,
    );
  const push = ([x, y]: any, impulse: any) => {
    for (const { body, side, arm } of bodies) {
      const [dx, dy, turn] = physics.impact_push(
        side,
        impulse,
        x,
        y,
        arm[0],
        arm[1],
        body.mass,
        body.inertia,
      );
      body.speed.x += dx;
      body.speed.y += dy;
      body.spin += turn;
    }
  };
  return { speed, ease, push };
}

/** The pushes of one contact in a step, which are found in turns: first against the slide, then
 * against coming closer. `kept` holds the pushes of the step before. */
function pressOf(pair: any, { normal, at }: Data, { elasticity, friction }: Data, kept: any) {
  const { speed, ease, push } = pairAt(pair, at);
  const along = [-normal[1], normal[0]];
  const [across, slide] = [normal, along].map(ease);
  const closing = speed(normal);
  const back = closing > BOUNCING ? elasticity * closing : 0;
  push(normal, -kept.press);
  push(along, kept.slide);
  return () => {
    if (!across) return;
    const most = friction * kept.press;
    const slid = Math.min(most, Math.max(-most, kept.slide - speed(along) / slide));
    push(along, slid - kept.slide);
    const pressed = Math.max(0, kept.press + (speed(normal) + back) / across);
    push(normal, kept.press - pressed);
    Object.assign(kept, { slide: slid, press: pressed, friction, bounces: back > 0 });
  };
}

/** One contact in a step. `nearest` gives the `room` between an item and what it meets, the way
 * `normal` there, the `points` where they press on each other, each with its `room`, and `at`, the
 * point where they push. `check` looks at the pushes that were found.
 *
 * `begin` gives the pushes of a step and `lying` pushes apart what touched then. `timeTo` is when a
 * fast item is to be stopped (`stops`), and `stopped` and `impact` are its pushes there. */
export function contactOf({ item, other, nearest, matter, check = () => {} }: Data) {
  const { skin, target, core, reach } = limitsOf(item, other);
  const bodies = [{ body: item, side: -1 }, ...(other ? [{ body: other, side: 1 }] : [])].filter(
    ({ body }: Data) => !body.anchored,
  );
  /** Pushes at one point, which also turns what does not have its middle behind it. */
  const pushAt = (at: any, normal: any, by: any) => {
    const levers = bodies.map(
      ({ body }: Data) => (at[0] - body.x) * normal[1] - (at[1] - body.y) * normal[0],
    );
    const force =
      by /
      bodies.reduce(
        (sum: any, { body }: Data, index: number) =>
          sum + 1 / body.mass + levers[index] ** 2 / body.inertia,
        0,
      );
    bodies.forEach(({ body, side }: Data, index: number) => {
      body.x += (side * force * normal[0]) / body.mass;
      body.y += (side * force * normal[1]) / body.mass;
      body.angle += (side * force * levers[index]) / body.inertia;
    });
  };
  /** Pushes once at every point, and tells whether that was the last push. */
  const apart = ({ share, last }: Data) => {
    const depths = nearest().points.map((_: any, index: number) => {
      const { points, normal } = nearest();
      const depth = skin - points[index].room;
      if (depth > DEPTH) pushAt(points[index].at, normal, share * (depth - DEPTH));
      return depth;
    });
    return Math.max(...depths) < last - 1e-6;
  };
  const touches = () => nearest().room < reach;
  let kept: Data | undefined;
  const pressed = (pushes: any) => ({
    turn: pressOf({ item, other }, nearest(), matter, pushes),
    done: () => check(pushes),
  });
  // Two that move are stopped only where gravity acts on one of them.
  const stops =
    bodies.length > 0 &&
    (bodies.length < 2 || bodies.some(({ body }: Data) => body.falls)) &&
    target < reach;
  return {
    bodies: bodies.map(({ body }: Data) => body),
    stops,
    touches,
    begin: () => {
      kept = touches() ? { press: 0, slide: 0 } : undefined;
      return kept ? [pressed(kept)] : [];
    },
    impact: () => pressed({ press: 0, slide: 0 }),
    lying: () => !kept || apart(PUSHES.lying),
    stopped: () => apart(PUSHES.stopped),
    timeTo: (step: Data) => (stops ? timeOf(bodies, nearest, { target, core }, step) : undefined),
  };
}
