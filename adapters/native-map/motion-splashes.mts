type Data = Record<string, any>;
import { paint } from "./rust.mts";
// The circle of ink that grows where a control is pressed. The platform paints it under the
// content of the control, so it is a node of its own. A free circle is a round node around the
// middle of the control. One that the control cuts off covers the control and is cut to the
// circle. The place of the press counts in pixels from the middle.
import { argumentsOf, gap } from "./motion-table.mts";
import { changeTiming, timingOf } from "./motion-timing.mts";
import { transform } from "./motion-tracks.mts";
import { COVERING } from "./motion-solvers.mts";

const px = (value: any) => ({ value, unit: "px" });
const length = (value: any, unit: string = "px") => ({ kind: "length", value, unit });

/** Moves the middle of a node to its corner, which stands in the middle of the control. */
const CENTERED = {
  translate: { x: { value: -50, unit: "percent" }, y: { value: -50, unit: "percent" } },
};

/** A circle of its own, which a scale brings to its size. */
function freeCircle({ radius, beyond, grows, place }: Data) {
  if (radius === undefined) gap("The radius of the splash follows from the size of the control");
  const full = radius + beyond;
  const style = [
    { property: "position", value: { kind: "keyword", value: "absolute" } },
    ...["top", "left"].map((property: any) => ({ property, value: length(50, "percent") })),
    ...["width", "height"].map((property: any) => ({ property, value: length(2 * full) })),
    { property: "borderRadius", value: length(50, "percent") },
  ];
  const at = (progress: any) => {
    const scale = paint.ink_radius(radius, beyond, grows[0], progress, 1, 0);
    const [x, y] = place.map((offset: any) => px(offset * (1 - progress)));
    return transform(
      { scale: { x: scale, y: scale } },
      ...(place.some(Boolean) ? [{ translate: { x, y } }] : []),
      CENTERED,
    );
  };
  return {
    style,
    track: {
      property: "transform",
      keyframes: [0, 1].map((offset: any) => ({ offset, value: at(offset) })),
    },
  };
}

/** The part of the circle inside the control. Without a radius it goes to the corners. */
function cutCircle({ radius, beyond, grows, place, corner, moves }: Data) {
  const sized = (progress: any) => {
    const size = paint.ink_radius(
      radius ?? 0,
      beyond,
      grows[0],
      progress,
      0,
      Number(radius === undefined),
    );
    const more = progress * beyond;
    if (radius !== undefined) return px(size);
    const corners = { value: size, unit: "percent" };
    return more ? { sum: [corners, px(more)] } : corners;
  };
  const at = (progress: any) => {
    const [x, y] = place.map((offset: any) => ({
      alignment: 0.5,
      offset: px(moves ? offset * (1 - progress) : offset),
    }));
    return {
      kind: "clipShape",
      clips: [{ shape: { circle: { radius: sized(progress), center: { x, y } } } }],
    };
  };
  const style = [
    ...COVERING,
    ...(corner ? [{ property: "borderRadius", value: length(corner) }] : []),
  ];
  return {
    style,
    track: {
      property: "clipShape",
      keyframes: [0, 1].map((offset: any) => ({ offset, value: at(offset) })),
    },
  };
}

const number = (value: any) => ({ kind: "number", value });
const shown = (frames: any[]) => ({
  property: "opacity",
  keyframes: frames.map(([offset, value]: any) => ({ offset, value: number(value) })),
});

/** How the circle grows and how much of it shows, for a control that is held or let go at once. */
function courses(
  platform: string,
  { splash }: Data,
  values: Data,
  { filled, held, backwards }: Data,
) {
  // Ink that grows by so many pixels per millisecond takes as long as its radius says.
  const $ms =
    splash.perMs &&
    Math.floor(
      (values[splash.radius] ??
        gap("The radius of the splash follows from the size of the control")) / splash.perMs,
    );
  const spec = filled(held ? splash.held : splash.timing, { ...values, $ms });
  const grows = splash.shows
    ? timingOf(platform, spec).timing
    : changeTiming(platform, spec, backwards).timing;
  if (!splash.shows) return { grows, shows: undefined };
  const { ms, frames } = held ? splash.appears : splash.shows;
  return { grows, shows: { timing: { durationMs: ms }, frames } };
}

/** The animations of the splash of a rule. `press.at` is where the finger is, `press.held`
 * says that it stays, and `backwards` that the circle shrinks again. */
export function splashMotion(
  platform: string,
  rule: Data,
  given: any,
  { filled, press = {}, backwards, trigger = { kind: "gesture" } }: Data,
) {
  const values = argumentsOf(rule, given);
  const { splash } = rule;
  const color = values[splash.color] ?? gap("A motion value is not known", splash.color);
  const moving = splash.moves !== undefined;
  if (moving && !press.at) gap("The place of the press is known only in playback");
  const cut = values[splash.cut] === true;
  const circle = {
    radius: values[splash.radius],
    beyond: splash.beyond ?? 0,
    grows: splash.grows,
    place: moving ? press.at : [0, 0],
  };
  const { style, track } = cut
    ? cutCircle({ ...circle, corner: values[splash.corner], moves: splash.moves !== "free" })
    : freeCircle(circle);
  const { grows, shows } = courses(platform, rule, values, {
    filled,
    held: press.held === true,
    backwards,
  });
  // The circle shows only while an animation runs.
  const part = {
    id: "splash",
    place: "under",
    style: [
      ...style,
      { property: "background", value: { kind: "color", value: color } },
      { property: "opacity", value: number(0) },
    ],
  };
  const keyframes = backwards
    ? track.keyframes
        .slice()
        .reverse()
        .map(({ value }: Data, offset: any) => ({ offset, value }))
    : track.keyframes;
  const growing = { ...track, keyframes };
  if (!shows)
    return [
      {
        trigger,
        part,
        timing: grows,
        tracks: [
          growing,
          shown([
            [0, 1],
            [1, 1],
          ]),
        ],
      },
    ];
  return [
    { trigger, part, timing: grows, tracks: [growing] },
    { trigger, part, timing: shows.timing, tracks: [shown(shows.frames)] },
  ];
}
