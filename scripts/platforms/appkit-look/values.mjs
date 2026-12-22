// Controls that show a value: sliders and progress indicators.
import { round, sized } from "./facts.mjs";
import { INACTIVE, plain, text, without } from "./shared.mjs";

/// The bar under the knob, the filled part up to the knob's center, and the knob at the
/// value. `knobRect` and `barRect` are AppKit's.
export function slider(facts) {
  const id = (size, ...states) => ["slider", size, ...states].join("-");
  const parts = (size) => facts.case(id(size)).parts;
  const bar = sized((size) => {
    const { barRect } = parts(size);
    return { top: barRect.y, height: barRect.height, borderRadius: barRect.height / 2 };
  });
  const knob = sized((size) => {
    const { knobRect } = parts(size);
    return { top: knobRect.y, width: knobRect.width, height: knobRect.height, borderRadius: knobRect.height / 2 };
  });
  const root = sized((size) => ({ height: facts.frame(id(size)).height }));
  const width = parts("regular").knobRect.width;
  const along = (plus) => ({ times: "value", percent: 100, dp: -width, plus });
  const color = (token, name) => facts.color(token, id("regular"), name);
  return {
    source: "slider",
    defaults: { minimum: 0, maximum: 1, value: 0 },
    plain: plain([...bar.entries, ...knob.entries, ...root.entries]),
    open: [INACTIVE, { what: "The shadow of the knob" }],
    root: {
      name: "track",
      style: { position: "relative", width: "fill", ...root.regular },
      when: root.entries,
      parts: [
        {
          name: "bar",
          source: "measured",
          style: { position: "absolute", left: 0, right: 0, background: color("sliderRest", "rest"), ...bar.regular },
          when: bar.entries,
        },
        {
          name: "filled",
          source: "measured",
          style: { position: "absolute", left: 0, width: along(width / 2), background: color("sliderFilled", "filled"), ...bar.regular },
          when: bar.entries,
        },
        {
          name: "knob",
          source: "measured",
          style: { position: "absolute", left: along(0), background: facts.color("sliderKnob", id("regular"), "knob", "color"), ...knob.regular },
          when: knob.entries,
        },
      ],
    },
  };
}

/// A determinate bar: the track, and the filled part as long as the value.
export function progress(facts) {
  const id = (size) => ["progress-bar", size].join("-");
  const track = sized((size) => {
    const ink = facts.case(id(size)).scenes.light.ink;
    return { top: ink.y, height: ink.height, borderRadius: facts.probe(id(size), "corner") };
  });
  const root = sized((size) => ({ height: facts.frame(id(size)).height }));
  const color = (token, name) => facts.color(token, id("regular"), name);
  return {
    source: "progress",
    defaults: { minimum: 0, maximum: 100, value: 0 },
    plain: plain([...track.entries, ...root.entries]),
    open: [INACTIVE],
    root: {
      name: "root",
      style: { position: "relative", width: "fill", ...root.regular },
      when: root.entries,
      parts: [
        {
          name: "track",
          source: "measured",
          style: { position: "absolute", left: 0, right: 0, background: color("progressRest", "rest"), ...track.regular },
          when: track.entries,
        },
        {
          name: "filled",
          source: "measured",
          style: {
            position: "absolute",
            left: 0,
            width: { times: "value", percent: 100 },
            background: color("progressFilled", "filled"),
            ...track.regular,
          },
          when: track.entries,
        },
      ],
    },
  };
}


/// A determinate spinner: a ring, and an arc from twelve o'clock as long as the value. The
/// arc's ends are round in the host's pictures.
export function ring(facts) {
  const id = (size) => ["progress-ring.determinate", size].join("-");
  const size = (one) => facts.frame(id(one)).width;
  const stroke = facts.probe(id("regular"), "stroke").height;
  const arc = (one) => ({ size: size(one), stroke, from: 0, round: true });
  const { regular, entries } = sized((one) => ({ square: size(one) }));
  const color = (token, name) => facts.color(token, id("regular"), name);
  return {
    source: "progress",
    defaults: { minimum: 0, maximum: 100, value: 0 },
    plain: plain(entries),
    open: [INACTIVE],
    root: {
      name: "ring",
      source: "measured",
      style: { position: "relative", ...regular },
      when: entries,
      parts: [
        {
          name: "track",
          source: "measured",
          style: { position: "absolute", left: 0, top: 0, square: "100%", color: color("ringRest", "rest") },
          arc: { ...arc("regular"), to: 1 },
        },
        {
          name: "filled",
          source: "measured",
          style: { position: "absolute", left: 0, top: 0, square: "100%", color: color("ringFilled", "filled") },
          arc: { ...arc("regular"), to: { times: "value", by: 1 } },
        },
      ],
    },
  };
}
