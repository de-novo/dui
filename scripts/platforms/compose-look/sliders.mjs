import { android } from "../../../adapters/native-map/rust.mts";
const { answer, clone, middle } = android.compose;
// The sliders of the `compose` look, of the 2024 Material 3 design: a thick track with a gap
// around a narrow handle, and a dot at the end of the inactive track. One description serves
// a slider that lies, one that stands, one whose track starts at its centre and one with two
// handles: they differ in the axis and in the pieces of the track.

/// What the slider pictures show (slider-compose-light@2x, rows 3 and 24) and `SliderDefaults`
/// does not answer: the track's height, its outer and inner corners, the handle's size, the
/// gap on each side of it, and the handle's width while focused or pressed.
const SLIDER = { track: 16, outer: 8, inner: 2, handle: { width: 4, height: 44 }, gap: 6, narrow: 2 };
/// From a handle's middle to the track beside it.
const REACH = SLIDER.handle.width / 2 + SLIDER.gap;

/// How the pieces of a slider lie: `start` and `end` are the sides its value grows between.
const LYING = { start: "left", end: "right", top: "top", length: "width", thickness: "height", corners: { start: ["TopLeft", "BottomLeft"], end: ["TopRight", "BottomRight"] } };
const STANDING = { start: "top", end: "bottom", top: "left", length: "height", thickness: "width", corners: { start: ["TopLeft", "TopRight"], end: ["BottomLeft", "BottomRight"] } };
const REVERSED = { ...STANDING, start: "bottom", end: "top", corners: { start: STANDING.corners.end, end: STANDING.corners.start } };

const STEPPED = ["!is:steps=0"];
const SMOOTH = ["is:steps=0"];
const at = (times, plus) => ({ times, percent: 100, plus });

/// The colors of a slider in its two states.
function paints(facts, tokens) {
  const id = "slider-compose";
  const color = (from, name, own) => tokens.of(answer(facts, from, (one) => one.colors[name]), own);
  const pair = (name, disabled, own) => ({ style: { background: color(id, name) }, when: [{ if: ["disabled"], style: { background: color(`${id}-disabled`, disabled, own) } }] });
  return {
    active: pair("activeTrack", "disabledActiveTrack"),
    inactive: pair("inactiveTrack", "disabledInactiveTrack"),
    thumb: pair("thumb", "disabledThumb", "sliderDisabledHandle"),
    activeTick: pair("activeTick", "disabledInactiveTrack"),
    inactiveTick: pair("inactiveTick", "disabledInactiveTick"),
  };
}

/// The pieces of a slider along an axis, in a rail whose ends are where the handle's middle
/// stands at the ends of the range, and `inset` from the ends of the track.
function pieces(axis, paint, dot, inset) {
  const { track, outer, inner, handle, narrow } = SLIDER;
  const across = (size) => ({ [axis.top]: (handle.height - size) / 2, [axis.thickness]: size });
  const round = (sides, radius) => Object.fromEntries(sides.map((side) => [`border${side}Radius`, radius]));
  /// A piece of track. An end without a place is the end of the track itself, and `upTo` is an
  /// end that follows from the start.
  const bar = (name, kind, { from, to, upTo }, more = {}) => ({
    name,
    ...more,
    style: {
      position: "absolute", ...across(track), [axis.start]: from ?? 0 - inset,
      ...(upTo ? { [axis.length]: at(upTo, inset - REACH) } : { [axis.end]: to ?? 0 - inset }),
      ...round(axis.corners.start, from === undefined ? outer : inner), ...round(axis.corners.end, to === undefined && !upTo ? outer : inner), ...paint[kind].style,
    },
    when: paint[kind].when,
  });
  const thumb = (name, value) => ({
    name,
    style: { position: "absolute", [axis.top]: 0, [axis.thickness]: handle.height, [axis.length]: handle.width, [axis.start]: at(value, -handle.width / 2), borderRadius: handle.width / 2, ...paint.thumb.style },
    when: [
      ...paint.thumb.when,
      ...["focused", "pressed"].map((state) => ({ if: [state], style: { [axis.length]: narrow, [axis.start]: at(value, -narrow / 2), borderRadius: narrow / 2 } })),
    ],
  });
  /// A dot in the round end of the track.
  const end = (name, side, kind, more = {}) => ({
    name, ...more, style: { position: "absolute", ...across(dot), [side]: outer - inset - dot / 2, [axis.length]: dot, borderRadius: dot / 2, ...paint[kind].style }, when: paint[kind].when,
  });
  return { bar, thumb, end };
}

/// A dot at every step, in the color of the piece of track it lies on. The dot under a handle
/// does not show.
function dots(axis, paint, dot, active, handles) {
  const direction = axis.length === "width" ? "row" : axis.start === "top" ? "column" : "column-reverse";
  const place = { position: "absolute", [axis.start]: -dot / 2, [axis.end]: -dot / 2, [axis.top]: (SLIDER.handle.height - dot) / 2 };
  const on = (rules) => rules.map(({ if: when, style }) => ({ if: [...active, ...when], style }));
  // The ends of the range are not steps: an empty dot stands for each.
  const edge = (name) => ({ name, style: { square: dot } });
  const step = {
    name: "step", repeat: "steps",
    style: { square: dot, borderRadius: dot / 2, ...paint.inactiveTick.style },
    when: [...paint.inactiveTick.when, { if: active, style: paint.activeTick.style }, ...on(paint.activeTick.when), ...handles.map((name) => ({ if: [`at:${name}`], style: { visibility: "hidden" } }))],
  };
  return { name: "steps", only: STEPPED, style: { ...place, direction, justifyContent: "spaceBetween" }, parts: [edge("from"), step, edge("to")] };
}

/// A rail for a slider without steps and one for a slider with them, whose first and last
/// step stand where the round ends of the track have their middle.
function rails(axis, only, paint, dot, build) {
  const across = { [axis.top]: 0, [axis.thickness]: SLIDER.handle.height };
  return [[SMOOTH, 0], [STEPPED, SLIDER.outer]].map(([which, inset]) => ({
    name: "rail",
    only: [...only, ...which],
    style: { position: "absolute", ...across, [axis.start]: SLIDER.handle.width / 2 + inset, [axis.end]: SLIDER.handle.width / 2 + inset },
    parts: build(pieces(axis, paint, dot, inset), inset > 0),
  }));
}

function plain(axis, only, paint, dot) {
  return rails(axis, only, paint, dot, ({ bar, thumb, end }, stepped) => [
    bar("active", "active", { to: at("rest", REACH) }),
    bar("inactive", "inactive", { from: at("value", REACH) }),
    ...(stepped ? [end("start", axis.start, "activeTick", { only: ["above:0"] }), dots(axis, paint, dot, ["below:value"], ["value"])] : []),
    end("stop", axis.end, "inactiveTick"),
    thumb("handle", "value"),
  ]);
}

/// A track that is active from its centre to the handle, on either side.
function centered(axis, only, paint, dot) {
  const { gap } = SLIDER;
  return rails(axis, only, paint, dot, ({ bar, thumb, end }, stepped) => {
    const [above, below] = [["above:0.5"], ["!above:0.5"]];
    return [
      bar("before", "inactive", { to: middle(gap) }, { only: above }),
      bar("active", "active", { from: middle(0), to: at("rest", REACH) }, { only: above }),
      bar("after", "inactive", { from: at("value", REACH) }, { only: above }),
      bar("before", "inactive", { to: at("rest", REACH) }, { only: below }),
      bar("active", "active", { from: at("value", REACH), to: middle(0) }, { only: below }),
      bar("after", "inactive", { from: middle(gap) }, { only: below }),
      end("start", axis.start, "inactiveTick"),
      ...(stepped ? [dots(axis, paint, dot, [], ["value"])] : []),
      end("stop", axis.end, "inactiveTick"),
      thumb("handle", "value"),
    ];
  });
}

const dotOf = (facts) => answer(facts, "slider-compose", (one) => one.trackStopIndicatorSize).light;
const { height: ACROSS } = SLIDER.handle;

export function slider(base, facts, tokens) {
  const [paint, dot] = [paints(facts, tokens), dotOf(facts)];
  const { minWidth, height: _, ...style } = base.root.style;
  const stands = "variant:vertical|vertical-reversed";
  return {
    ...clone(base),
    source: "measured",
    defaults: { ...base.defaults, steps: 0 },
    root: {
      name: "target",
      style: { ...style, minWidth, height: ACROSS },
      when: [{ if: [stands], style: { width: ACROSS, minWidth: 0, height: "fill", minHeight: minWidth } }],
      parts: [
        ...plain(LYING, [`!${stands}|centered`], paint, dot),
        ...plain(STANDING, ["variant:vertical"], paint, dot),
        ...plain(REVERSED, ["variant:vertical-reversed"], paint, dot),
        ...centered(LYING, ["variant:centered"], paint, dot),
      ],
    },
  };
}

/// Two handles with the active track between them.
export function rangeSlider(base, facts, tokens) {
  const [paint, dot] = [paints(facts, tokens), dotOf(facts)];
  const parts = rails(LYING, [], paint, dot, ({ bar, thumb, end }, stepped) => [
    bar("before", "inactive", { upTo: "start" }),
    bar("active", "active", { from: at("start", REACH), to: at("rest", REACH) }),
    bar("after", "inactive", { from: at("value", REACH) }),
    end("start", LYING.start, "inactiveTick"),
    ...(stepped ? [dots(LYING, paint, dot, ["below:value", "!below:start"], ["start", "value"])] : []),
    end("stop", LYING.end, "inactiveTick"),
    thumb("start-handle", "start"),
    thumb("end-handle", "value"),
  ]);
  return { ...clone(base), source: "measured", defaults: { ...base.defaults, steps: 0 }, root: { name: "target", style: { ...base.root.style, height: ACROSS }, parts } };
}
