// Sliders and progress.
import { amount } from "../android-material-look/shared.mjs";
import { ROUND, agrees, rule } from "./shared.mjs";

/// The knob is 20dp wide on a track of 4dp, whose round ends lie outside the way of the knob.
const [KNOB, TRACK] = [20, 4];
const CAP = TRACK / 2;
/// The middle of the knob stands this far from the ends of the view at 0 and at 100%.
const SIDE = 16;

const line = (name, edges, background, disabled) => ({
  name,
  style: { position: "absolute", top: (KNOB - TRACK) / 2, height: TRACK, ...edges, background },
  when: [rule(["disabled"], { background: disabled })],
});
const [active, inactive] = [
  (name, edges) => line(name, edges, "$primary", "$onSurface/0.32"),
  (name, edges) => line(name, edges, "$primary/0.24", "$onSurface/0.12"),
];
const from = { borderTopLeftRadius: CAP, borderBottomLeftRadius: CAP };
const to = { borderTopRightRadius: CAP, borderBottomRightRadius: CAP };

/// The library paints this shadow itself, not the light of the screen: a dark rim of the knob,
/// a pixel lower than it, that fades within two pixels.
const KNOB_SHADOW = "0px 0.5px 1px 0.5px #00000044";

/// The track ends at a knob that lets the page through, which is drawn here in the color that it
/// has on the page.
const knob = (name, number) => ({
  name,
  style: {
    position: "absolute",
    top: 0,
    left: amount(number, -KNOB / 2),
    square: KNOB,
    borderRadius: ROUND,
    background: "$primary",
    boxShadow: KNOB_SHADOW,
  },
  when: [rule(["disabled"], { background: "$markDisabled" })],
});

/// The highlight around the knob; a finger grows it to the same circle.
const highlight = (state) => ({
  name: "halo",
  only: [state, "!disabled"],
  style: {
    position: "absolute",
    top: KNOB / 2 - 24,
    left: amount("value", -24),
    square: 48,
    borderRadius: ROUND,
    background: "$primary/0.145",
  },
});

/// A round mark at each step and at both ends of the way of the knob, on what is chosen of the
/// track (`chosen`) and on the rest. The knob covers the mark at its own place.
const MARK = 2;
const [ON_ACTIVE, ON_REST] = [
  ["$onPrimary/0.54", "$onPrimary/0.12"],
  ["$primary/0.54", "$onSurface/0.12"],
];
function marks(chosen, first) {
  const mark = (name, [background, disabled], more) => ({
    name,
    style: { square: MARK, borderRadius: ROUND, background },
    when: [rule(["disabled"], { background: disabled })],
    ...more,
  });
  const step = mark("step", ON_REST, { repeat: "steps" });
  step.when.push(
    rule(chosen, { background: ON_ACTIVE[0] }),
    rule([...chosen, "disabled"], { background: ON_ACTIVE[1] }),
  );
  return {
    name: "steps",
    only: ["!is:steps=0"],
    style: {
      position: "absolute",
      left: -MARK / 2,
      right: -MARK / 2,
      top: (KNOB - MARK) / 2,
      direction: "row",
      justifyContent: "spaceBetween",
    },
    parts: [mark("from", first), step, mark("to", ON_REST)],
  };
}

function rail(facts, id, parts) {
  const { height } = facts.size(id);
  const painted = facts.probe(id, "row").filter(([, , paint]) => paint !== "#00000000");
  agrees(SIDE - CAP, painted[0][0], "the start of the track");
  return {
    root: {
      name: "target",
      style: { width: "fill", minWidth: 96, height, justifyContent: "center", direction: "column" },
      parts: [
        {
          name: "rail",
          style: { height: KNOB, marginX: SIDE },
          parts,
        },
      ],
    },
  };
}

export function slider({ base, facts }) {
  facts.paint("slider-focused", "halo", "$primary/0.145");
  const entry = rail(facts, "slider", [
    active("active", { left: -CAP, right: amount("rest", 0), ...from }),
    inactive("inactive", { left: amount("value", 0), right: -CAP, ...to }),
    marks(["below:value"], ON_ACTIVE),
    highlight("focused"),
    highlight("pressed"),
    knob("handle", "value"),
  ]);
  return { ...entry, defaults: { ...base.slider.defaults, steps: 0 } };
}

export function rangeSlider({ compose, facts }) {
  const entry = rail(facts, "range-slider", [
    inactive("before", { left: -CAP, width: amount("start", CAP), ...from }),
    active("active", { left: amount("start", 0), right: amount("rest", 0) }),
    inactive("after", { left: amount("value", 0), right: -CAP, ...to }),
    marks(["below:value", "!below:start"], ON_REST),
    knob("start-handle", "start"),
    knob("end-handle", "value"),
  ]);
  return { ...entry, defaults: compose["range-slider"].defaults };
}

const KNOWN = ["has:value", "!indeterminate"];

/// The bar has straight ends and no room between what is done and the rest.
export function progressBar({ base, facts }) {
  const { width, height } = facts.size("progress-bar");
  const [done, rest] = facts.probe("progress-bar", "row");
  agrees(0.4 * width, done[1], "the end of the bar");
  agrees(0.4 * width, rest[0], "the start of the rest");
  const place = { position: "absolute", top: 0, height };
  return {
    root: {
      name: "bar",
      style: { height, minWidth: 80, width: "fill", background: "$progressTrack" },
      parts: [
        {
          name: "indicator",
          only: KNOWN,
          style: { ...place, left: 0, width: amount("value", 0), background: "$primary" },
        },
      ],
    },
    open: base["progress-bar"].open,
  };
}

/// The ring has no track, and its ends are straight.
export function progressRing({ base, facts }) {
  const { width } = facts.size("progress-ring");
  const [, first] = facts.probe("progress-ring", "column");
  const room = agrees(4, first[0], "the room around the ring");
  return {
    root: {
      name: "ring",
      style: { square: width },
      parts: [
        {
          name: "indicator",
          only: KNOWN,
          style: { inset: room, color: "$primary" },
          arc: { size: width - 2 * room, stroke: 4, from: 0, to: { times: "value" } },
        },
      ],
    },
    open: base["progress-ring"].open,
  };
}
