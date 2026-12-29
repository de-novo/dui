// Controls that show a value: sliders and progress indicators.
import { SIZES, round, sizeName, sized } from "../../../target/look-tools/look-facts.cjs";
import { spinner, spinnerSizes } from "./spinner.mjs";
import { movingBar } from "./moving-bar.mjs";
import { layerShadows } from "./paint.mjs";
import { plain } from "./shared.mjs";
import { turned } from "./turned.mjs";

/// The geometry of a slider in each size, read from the cases `prefix-<size>`: the frame's
/// height, AppKit's bar and knob rects, and where the knob and the filled part reach at the
/// value, which leaves the knob's width at the end.
function sliderGeometry(facts, prefix) {
  const parts = (size) => facts.case(`${prefix}-${size}`).parts;
  const along = (width, plus, times = "value") => ({ times, percent: 100, dp: -width, plus });
  const between = (from, to) => sized((size) => {
    const { width } = parts(size).knobRect;
    return { left: along(width, width / 2, from), right: along(width, width / 2, to) };
  });
  return {
    root: sized((size) => ({ height: facts.frame(`${prefix}-${size}`).height })),
    bar: sized((size) => {
      const { barRect } = parts(size);
      return { top: barRect.y, height: barRect.height, borderRadius: barRect.height / 2 };
    }),
    filled: sized((size) => ({ width: along(parts(size).knobRect.width, parts(size).knobRect.width / 2) })),
    above: between("neutral", "rest"),
    below: between("value", "neutral-rest"),
    knob: sized((size) => {
      const { knobRect } = parts(size);
      return {
        left: along(knobRect.width, 0),
        top: knobRect.y,
        width: knobRect.width,
        height: knobRect.height,
        borderRadius: Math.min(knobRect.width, knobRect.height) / 2,
      };
    }),
  };
}

const VERTICAL = "has:vertical";

/// The entries of a variant's geometry after the plain one: its regular size, then each size
/// that differs from it.
const variantEntries = (variant, { regular, entries }) => [
  { if: [variant], style: regular },
  ...entries.map((entry) => ({ if: [variant, ...entry.if], style: entry.style })),
];

/// The tick marks under the bar, as many as the control states, spaced evenly from the
/// first to the last mark the host measured.
function tickMarks(facts, prefix) {
  const id = (size) => `${prefix}-${size}`;
  const row = sized((size) => {
    const first = facts.probe(id(size), "firstTick");
    const last = facts.probe(id(size), "lastTick");
    return {
      left: first.x,
      right: round(facts.frame(id(size)).width - last.x - last.width),
      top: first.y,
      height: first.height,
    };
  });
  const mark = facts.probe(id("regular"), "firstTick");
  return {
    name: "ticks",
    source: "measured",
    only: [`!${VERTICAL}`, "variant:ticks", "has:tickMarks"],
    style: { position: "absolute", justifyContent: "spaceBetween", ...row.regular },
    when: row.entries,
    parts: [
      {
        name: "tick",
        repeat: "tickMarks",
        style: {
          width: mark.width,
          height: mark.height,
          borderRadius: round(Math.sqrt(Math.max(0, (mark.width * mark.height - mark.area) / (4 - Math.PI)))),
          background: facts.color("sliderTick", id("regular"), "firstTick", "color"),
        },
        // The host measures the light one; dark, it is too faint to be told from the window.
        when: [{ if: ["disabled"], style: { background: "$quaternaryLabel" } }],
      },
    ],
  };
}

/// The bar under the knob, the filled part up to the knob's center, and the knob at the
/// value. `knobRect` and `barRect` are AppKit's. A slider with tick marks has its own
/// geometry, and the marks under its bar. A vertical one is the same turned.
export function slider(facts) {
  const id = (size, ...states) => ["slider", size, ...states].join("-");
  const plainSizes = sliderGeometry(facts, "slider");
  const ticks = sliderGeometry(facts, "slider.ticks");
  const { root, bar, knob } = plainSizes;
  const color = (token, name) => facts.color(token, id("regular"), name);
  const whens = (name) => [...plainSizes[name].entries, ...variantEntries("variant:ticks", ticks[name])];
  const background = color("sliderFilled", "filled");
  const disabled = { if: ["disabled"], style: { background: facts.color("sliderFilledDisabled", id("regular", "disabled"), "filled") } };
  const untinted = { if: ["has:untinted"], style: { background: facts.color("sliderUntinted", "slider-untinted-regular", "filled") } };
  /// The part of the bar between the knob and where the value counts from: the start, or the
  /// neutral value of the app. One at an end of the range lies at that end of the bar.
  const fill = (name, only, place, ends = []) => ({
    name,
    source: "measured",
    only,
    style: { position: "absolute", ...place, background, ...bar.regular, ...plainSizes[name].regular },
    when: [...whens("bar"), ...whens(name), ...ends, untinted, disabled],
  });
  const parts = [
    {
      name: "bar",
      source: "measured",
      style: { position: "absolute", left: 0, right: 0, background: color("sliderRest", "rest"), ...bar.regular },
      when: whens("bar"),
    },
    fill("filled", ["!has:neutral"], { left: 0 }),
    fill("above", ["has:neutral", "above:neutral"], {}, [{ if: ["!less:minimum=neutral"], style: { left: 0 } }]),
    fill("below", ["has:neutral", "!above:neutral"], {}, [{ if: ["!less:neutral=maximum"], style: { right: 0 } }]),
    {
      name: "knob",
      source: "measured",
      style: {
        position: "absolute",
        background: facts.color("sliderKnob", id("regular"), "knob", "color"),
        boxShadow: layerShadows(facts, "knobShadow", id("regular")),
        ...knob.regular,
      },
      when: whens("knob"),
    },
  ];
  const upright = (part) => ({ ...turned(part), only: [VERTICAL, ...(part.only ?? [])] });
  const level = (part) => ({ ...part, only: [`!${VERTICAL}`, ...(part.only ?? [])] });
  return {
    source: "slider",
    defaults: { minimum: 0, maximum: 1, value: 0 },
    plain: plain([...bar.entries, ...knob.entries, ...root.entries, ...plainSizes.filled.entries]),
    open: [
      { if: ["variant:ticks", VERTICAL], what: "The tick marks beside a vertical slider" },
      { if: ["variant:ticks", "!has:tickMarks"], what: "The tick marks, whose number the control does not state" },
    ],
    root: {
      name: "track",
      style: { position: "relative", width: "fill", ...root.regular },
      when: [
        ...whens("root"),
        { if: [VERTICAL], style: { width: root.regular.height, height: "fill" } },
        ...whens("root").map((entry) => ({ if: [VERTICAL, ...entry.if], style: { width: entry.style.height, height: "fill" } })),
      ],
      parts: [...parts.slice(0, -1).map(level), tickMarks(facts, "slider.ticks"), level(parts.at(-1)), ...parts.map(upright)],
    },
  };
}

/// How a bar of each size lies in its frame.
function barSizes(facts) {
  const parts = (size, part = "") => facts.case(`progress-bar${part}-${size}`).parts;
  const track = sized((size) => ({ top: parts(size).track.y, height: parts(size).track.height, borderRadius: parts(size).radius }));
  // The filled part begins before the track, which cuts it. One that is too short for its round
  // ends is pressed together with them.
  const filled = sized((size) => ({
    left: parts(size).filled.x,
    minWidth: parts(["mini", "small"].includes(size) ? "small" : "regular", "-empty").filled.width,
    borderRadius: parts(size).radius,
  }));
  const root = sized((size) => ({ height: facts.frame(`progress-bar-${size}`).height }));
  return { track, filled, root };
}

/// The track of a bar, and its filled part as long as the value.
function knownBar(facts, { track, filled }) {
  const color = (token, name) => facts.color(token, "progress-bar-regular", name);
  return [
    {
      name: "track",
      source: "measured",
      style: { position: "absolute", left: 0, right: 0, background: color("progressRest", "rest"), ...track.regular },
      when: track.entries,
    },
    {
      name: "inside",
      source: "measured",
      only: ["!indeterminate"],
      style: { position: "absolute", left: 0, right: 0, overflow: "hidden", ...track.regular },
      when: track.entries,
      parts: [
        {
          name: "filled",
          source: "measured",
          style: { position: "absolute", top: 0, bottom: 0, width: { times: "value", percent: 100 }, background: color("progressFilled", "filled"), ...filled.regular },
          when: [...filled.entries, { if: ["!above:0"], style: { borderRadius: "50%" } }],
        },
      ],
    },
  ];
}

/// The bar of the usual size, as another control draws it.
export function plainBar(facts) {
  const { track, filled, root } = barSizes(facts);
  const [regular, inside] = [track, filled].map((one) => ({ ...one, entries: [] }));
  return { name: "bar", style: { position: "relative", width: "fill", ...root.regular }, parts: knownBar(facts, { track: regular, filled: inside }) };
}

/// A bar: the track, and the filled part as long as the value or the pill of an unknown one.
export function progress(facts) {
  const { track, filled, root } = barSizes(facts);
  return {
    source: "progress",
    defaults: { minimum: 0, maximum: 100, value: 0 },
    plain: plain([...track.entries, ...root.entries]),
    root: {
      name: "root",
      style: { position: "relative", width: "fill", ...root.regular },
      when: root.entries,
      parts: [
        ...knownBar(facts, { track, filled }),
        movingBar(facts, track, "$progressFilled"),
      ],
    },
  };
}


/// A determinate spinner: a ring, and an arc from twelve o'clock as long as the value. The
/// arc's ends are round in the host's pictures.
/// The sizes that draw the same arc, each with the conditions that pick it: the regular
/// group by the sizes it is not, the others by name.
function arcGroups(arcOf) {
  const groups = new Map();
  for (const size of SIZES) {
    const key = JSON.stringify(arcOf(size));
    groups.set(key, [...(groups.get(key) ?? []), size]);
  }
  const all = [...groups.values()];
  const regular = all.find((sizes) => sizes.includes("regular"));
  const others = all.filter((sizes) => sizes !== regular);
  return all.flatMap((sizes) =>
    sizes === regular
      ? [{ size: "regular", only: others.flat().map((one) => `!size:${sizeName(one)}`) }]
      : sizes.map((one) => ({ size: one, only: [`size:${sizeName(one)}`] })),
  );
}

/// A spinner: a track and the filled arc, at each size's own frame and stroke, or the turning
/// spokes of an unknown progress.
export function ring(facts) {
  const id = (size) => ["progress-ring.determinate", size].join("-");
  const size = (one) => facts.frame(id(one)).width;
  const arcOf = (one) => ({ size: size(one), stroke: facts.probe(id(one), "stroke").height, from: 0, round: true });
  const { regular, entries } = sized((one) => ({ square: size(one) }));
  const color = (token, name) => facts.color(token, id("regular"), name);
  const parts = arcGroups(arcOf).flatMap(({ size: one, only }) => {
    const part = (name, token, to) => ({
      name,
      source: "measured",
      only: ["!indeterminate", ...only],
      style: { position: "absolute", left: 0, top: 0, square: "100%", color: color(token, name === "track" ? "rest" : "filled") },
      arc: { ...arcOf(one), to },
    });
    return [part("track", "ringRest", 1), part("filled", "ringFilled", { times: "value", by: 1 })];
  });
  return {
    source: "progress",
    defaults: { minimum: 0, maximum: 100, value: 0 },
    plain: [...plain(entries), "determinate"],
    root: {
      name: "ring",
      source: "measured",
      style: { position: "relative", ...regular },
      when: [...entries, ...spinnerSizes(facts, regular.square)],
      parts: [...parts, spinner(facts)],
    },
  };
}
