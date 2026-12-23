// A screen that grows out of an element of the one below and goes back into it
// (`UIViewController.Transition.zoom`, SwiftUI's `navigationTransition(.zoom)`), as measured with
// scripts/platforms/uikit-motion-host. A box goes from the element to the screen. In it lie the
// element and the screen, each with its own size and scale, and one fades in over the other.
import { faded } from "./motion-colors.mjs";
import { dimmingPart } from "./motion-dimming.mjs";
import { springAt } from "./motion-springs.mjs";
import { gap } from "./motion-table.mjs";
import { thinned } from "./motion-thin.mjs";
import { transform } from "./motion-tracks.mjs";
import { COVERING } from "./motion-veils.mjs";

const px = (value) => ({ value, unit: "px" });
const length = (value) => ({ kind: "length", ...px(value) });
const number = (value) => ({ kind: "number", value });
const CLEAR = { kind: "color", value: "#00000000" };
const mix = (from, to, share) => from + (to - from) * share;

/** Straight lines between the keyframes miss no edge by more than this, in points. A step of a
 * color or of an opacity counts as `TONE` points. */
const SEEN = 0.1;
const TONE = 12;
/** So many places along the way are looked at. */
const LOOKS = 128;
const FRAME = 1 / 60;
const LOOKS_PER_FRAME = 8;

function known({ size, source }) {
  if (![size?.width, size?.height].every(Number.isFinite))
    gap("The size of the element is not known");
  if (![source?.x, source?.y, source?.width, source?.height].every(Number.isFinite) || !source.node)
    gap("The element that the screen grows from is not known");
}

/** The two ends of the way. `unit` is how large the box is measured at the element: UIKit
 * scales the whole box on the way in, and gives it its size on the way back. */
function endsOf({ size, source, cornerRadius = 0 }, aligned, phase) {
  const area = aligned ?? { x: 0, y: 0, ...size };
  if (![area.x, area.y, area.width, area.height].every(Number.isFinite))
    gap("The rectangle that the element is aligned with is not known");
  const fits = Math.min(area.width / source.width, area.height / source.height);
  const unit =
    phase === "enter" ? 1 / Math.max(source.width / size.width, source.height / size.height) : 1;
  const element = {
    outer: 1 / unit,
    width: source.width * unit,
    height: source.height * unit,
    x: source.x + source.width / 2,
    y: source.y + source.height / 2,
    screen: unit / fits,
    screenX: (-area.x * unit) / fits,
    screenY: (-area.y * unit) / fits,
    element: unit,
    elementX: 0,
    elementY: 0,
    radius: (source.cornerRadius ?? 0) * unit,
  };
  const whole = {
    outer: 1,
    ...size,
    x: size.width / 2,
    y: size.height / 2,
    screen: 1,
    screenX: 0,
    screenY: 0,
    element: fits,
    elementX: area.x,
    elementY: area.y,
    radius: cornerRadius,
  };
  return phase === "enter" ? [element, whole] : [whole, element];
}

/** The box and what lies in it after a `share` of the way. */
function momentOf([from, to], over, { offset, share, shrink = 0 }) {
  const at = Object.fromEntries(
    Object.keys(from).map((key) => [key, mix(from[key], to[key], share)]),
  );
  const outer = at.outer * (1 - shrink);
  const [x, y] = ["x", "y"].map((axis) => mix(from[axis], to[axis], share - shrink));
  const box = {
    x: x - (at.width * outer) / 2,
    y: y - (at.height * outer) / 2,
    width: at.width * outer,
    height: at.height * outer,
  };
  const inside = (name) => ({
    x: box.x + at[name + "X"] * outer,
    y: box.y + at[name + "Y"] * outer,
    scale: at[name] * outer,
  });
  return {
    offset,
    share,
    shown: Math.min(share / over, 1),
    box,
    radius: at.radius * outer,
    screen: inside("screen"),
    element: inside("element"),
  };
}

/** SwiftUI makes the box smaller on the way back, by up to `most` of its size, and its middle
 * stays behind by the same share. The amount follows what is left of the way, a frame late, with
 * the same spring. */
function shrinking(spring, most, seconds) {
  const left = (time) => (time > 0 ? -springAt(spring, -1, 0, time).place : 1);
  const frames = Math.ceil(seconds / FRAME);
  const rows = [];
  let [amount, speed, goal] = [0, 0, 1];
  for (let frame = 0; frame < frames; frame++) {
    const within = (part) => springAt(spring, amount - goal, speed, part * FRAME);
    for (let part = 0; part < 1; part += 1 / LOOKS_PER_FRAME)
      rows.push({
        offset: (frame + part) / frames,
        share: 1 - left((frame + part) * FRAME),
        shrink: (goal + within(part).place) * most,
      });
    const next = within(1);
    [amount, speed, goal] = [goal + next.place, next.speed, left(frame * FRAME)];
  }
  return [...rows, { offset: 1, share: 1, shrink: 0 }];
}

/** The box as a content sees it, which has a scale of its own. */
const seenFrom = ({ x, y, scale }, { box, radius }) => ({
  x: (box.x - x) / scale,
  y: (box.y - y) / scale,
  width: box.width / scale,
  height: box.height / scale,
  radius: radius / scale,
});

/** What straight lines have to keep to: every edge, the corners, the tones, and the box as each
 * content sees it, as large as it is drawn at most. */
function edges(moment, { size, source, most }) {
  const { box, screen, element, share, shown, radius } = moment;
  const cuts = ["screen", "element"].flatMap((name) =>
    Object.values(seenFrom(moment[name], moment)).map((value) => value * most[name]),
  );
  const ends = [
    [screen, Math.max(size.width, size.height)],
    [element, Math.max(source.width, source.height)],
  ].flatMap(([{ x, y, scale }, extent]) => [x, y, x + scale * extent, y + scale * extent]);
  return [
    box.x,
    box.y,
    box.x + box.width,
    box.y + box.height,
    radius,
    ...ends,
    ...cuts,
    share * TONE,
    shown * TONE,
  ];
}

function kept(moments, context) {
  const largest = (name) => Math.max(...moments.map((moment) => moment[name].scale));
  const most = { screen: largest("screen"), element: largest("element") };
  const rows = moments.map((moment) => [moment.offset, ...edges(moment, { ...context, most })]);
  const offsets = new Set(thinned(rows, SEEN).map(([offset]) => offset));
  return moments.filter(({ offset }) => offsets.has(offset));
}

const framed = (moments, value) =>
  moments.map((moment) => ({ offset: moment.offset, value: value(moment) }));
/** What lies on top fades in. */
const fading = (moments) => framed(moments, ({ shown }) => number(shown));

/** The tracks that put a content of `size` into the box, whose own place is the corner of the
 * screen, and cut it there. */
function placedIn(moments, name, size, [across, down]) {
  const moved = ({ [name]: { x, y, scale } }) =>
    transform(
      { scale: { x: scale, y: scale } },
      {
        translate: {
          x: px(x - across * size.width * (1 - scale)),
          y: px(y - down * size.height * (1 - scale)),
        },
      },
    );
  const cut = (moment) => {
    const { x, y, width, height, radius } = seenFrom(moment[name], moment);
    const corner = { x: px(radius), y: px(radius) };
    const round = radius
      ? { round: { topLeft: corner, topRight: corner, bottomRight: corner, bottomLeft: corner } }
      : {};
    return {
      kind: "clipShape",
      clips: [
        { shape: { xywh: { x: px(x), y: px(y), width: px(width), height: px(height), ...round } } },
      ],
    };
  };
  const added = framed(moments, moved).map((frame) => ({ ...frame, composition: "add" }));
  return [
    { property: "transform", part: "functions", keyframes: added },
    { property: "clipShape", keyframes: framed(moments, cut) },
  ];
}

const channels = (color) =>
  [1, 3, 5, 7].map((at) =>
    parseInt(
      faded(color, 1, "background")
        .padEnd(9, "f")
        .slice(at, at + 2),
      16,
    ),
  );

function mixed(from, to, share) {
  const [one, other] = [channels(from), channels(to)];
  const hex = one.map((value, index) =>
    Math.round(mix(value, other[index], share))
      .toString(16)
      .padStart(2, "0"),
  );
  return {
    kind: "color",
    value: "#" + hex.join("").replace(/ff$/, (alpha) => (hex[3] === "ff" ? "" : alpha)),
  };
}

/** The nodes that UIKit adds: the shade over the screen below, the ground of the box and a copy
 * of the element. They go when the way ends. */
function partsOf(rule, values, phase, moments, context) {
  const { source, background = "#00000000" } = context;
  const shade = values[rule.shade];
  const grounds = [source.background ?? "#00000000", background];
  const [from, to] = phase === "enter" ? grounds : grounds.toReversed();
  const shareOf = ({ share }) => Math.min(Math.max(phase === "enter" ? share : 1 - share, 0), 1);
  const shaded = (moment) => ({ kind: "color", value: faded(shade, shareOf(moment), "shade") });
  const gone = { offset: 1, value: CLEAR };
  const sides = {
    left: ({ box }) => box.x,
    top: ({ box }) => box.y,
    width: ({ box }) => box.width,
    height: ({ box }) => box.height,
  };
  const place = phase === "enter" ? "before" : "after";
  const absolute = COVERING.slice(0, 1);
  const copied = [
    ...absolute,
    ...Object.entries({ left: 0, top: 0, width: source.width, height: source.height }).map(
      ([property, value]) => ({ property, value: length(value) }),
    ),
    { property: "opacity", value: number(0) },
  ];
  const shown =
    phase === "enter"
      ? [
          { offset: 0, value: number(1) },
          { offset: 1, value: number(1) },
        ]
      : fading(moments);
  return [
    {
      part: { id: "zoom-shade", place: "before", style: COVERING },
      tracks: [{ property: "background", keyframes: [...framed(moments, shaded), gone] }],
    },
    ...dimmingPart(rule.effects, values[rule.effect], context, {
      framed: (value) => framed(moments, value),
      shareOf,
    }),
    {
      part: { id: "zoom-ground", place: "before", style: absolute },
      tracks: [
        {
          property: "background",
          keyframes: [...framed(moments, ({ share }) => mixed(from, to, Math.min(share, 1))), gone],
        },
        ...Object.entries(sides).map(([property, side]) => ({
          property,
          keyframes: framed(moments, (moment) => length(side(moment))),
        })),
        { property: "borderRadius", keyframes: framed(moments, ({ radius }) => length(radius)) },
      ],
    },
    {
      part: { id: `zoom-element-${place}`, place, style: copied, copyOf: source.node },
      tracks: [
        ...placedIn(moments, "element", source, [0.5, 0.5]),
        { property: "opacity", keyframes: [...shown, { offset: 1, value: number(0) }] },
      ],
    },
  ];
}

/** The effects of one phase. `rule.springs` has the spring of each, `rule.over` the share of the
 * way in which one content fades in over the other, and `rule.shrinks` the points of SwiftUI. */
export function zoomEffects(rule, values, phase, context) {
  known(context);
  const spring = { mass: 1, ...rule.springs[phase] };
  const { size } = context;
  const ends = endsOf(context, values[rule.aligned], phase);
  const shrinks = phase === "exit" && rule.shrinks;
  const way = shrinks
    ? shrinking(spring, rule.shrinks / size.width, rule.seconds)
    : Array.from({ length: LOOKS + 1 }, (_, index) => ({
        offset: index / LOOKS,
        share: index / LOOKS,
      }));
  const moments = kept(
    way.map((row) => momentOf(ends, rule.over, row)),
    context,
  );
  const timing = shrinks
    ? {
        type: "CAMediaTiming",
        arguments: {
          duration: rule.seconds,
          fillMode: "both",
          timingFunction: "CAMediaTimingFunctionName.linear",
        },
      }
    : { type: "UISpringTimingParameters", arguments: spring };
  const tracks = placedIn(moments, "screen", size, context.origin);
  if (phase === "enter") tracks.push({ property: "opacity", keyframes: fading(moments) });
  return [...partsOf(rule, values, phase, moments, context), { tracks }].map((effect) => ({
    phase,
    timing,
    ...effect,
  }));
}
