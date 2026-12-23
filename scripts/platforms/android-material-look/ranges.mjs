// Sliders and progress, whose shapes are the newer ones that `compose` draws too.
import { agrees, amount, clone, part, rule } from "./shared.mjs";
import { stepMarks } from "./steps.mjs";

/// The middle of the handle stands this far from the ends of the view at 0 and at 100%, and the
/// track goes on for the size of its corner.
const [SIDE, CORNER] = [22, 8];
/// The room between the middle of a handle and the track on each side of it.
const GAP = 6;

/// The rails of `compose`, without steps and with them, on the library's measures; `place` puts
/// the parts of one.
function rails(compose, facts, id, handles, place) {
  const { root, ...entry } = clone(compose);
  const [first] = facts.probe(id, "row").filter(([start]) => start >= 14);
  agrees(SIDE - CORNER, first[0], "the start of the track");
  for (const own of root.parts.filter(isAcross)) {
    own.style = { ...own.style, left: SIDE, right: SIDE };
    for (const one of handles)
      (part(own, one).when ??= []).unshift(
        rule(["disabled"], { background: "$sliderDisabledHandle" }),
      );
    place(own);
  }
  return { ...entry, root };
}
const isAcross = ({ only }) => !only.some((one) => one.startsWith("variant:"));

/// The marks at the ends of the track are in the color of what stands on it.
const stop = (one, side) => ({
  ...one,
  style: {
    ...one.style,
    [side]: 6 - CORNER,
    background: "$onSecondaryContainer",
  },
  when: [rule(["disabled"], { background: "$onSurface" })],
});

/// The marks of the steps: `ACTIVE` ones stand on the part of the track that is chosen.
const ACTIVE = ["$onPrimary", "$inverseOnSurface"];
const QUIET = ["$onSecondaryContainer", "$onSurface"];
const { before, between, after } = stepMarks({ size: 4, top: 20, cap: CORNER, gap: GAP });

/// Puts the marks in place of those of `compose`, which draws one for every step.
function marked(own, marks) {
  own.parts = own.parts
    .filter(({ name }) => !["start", "stop"].includes(name))
    .flatMap((one) => (one.name === "steps" ? marks : [one]));
}

const stepped = (own) => own.parts.some(({ name }) => name === "steps");

/// The library draws at most one mark for every 8dp of the track, and none whose middle lies
/// within the gap beside the handle. How many fit is known in the layout only, so a look can cut
/// such a mark but not leave it out.
const CUT = {
  if: ["!is:steps=0"],
  what: "With more steps than marks fit, a mark in the gap beside the handle is cut instead of left out",
};
const withOpen = (entry, one) => ({ ...entry, open: [...(entry.open ?? []), one] });

export const slider = ({ compose, facts }) =>
  withOpen(rails(compose.slider, facts, "slider", ["handle"], (own) => {
    Object.assign(part(own, "active").style, {
      left: -CORNER,
      right: amount("rest", GAP),
    });
    Object.assign(part(own, "inactive").style, {
      left: amount("value", GAP),
      right: -CORNER,
    });
    if (stepped(own)) {
      facts.paint("slider-steps", "row.4.2", "$onPrimary");
      marked(own, [before("value", ACTIVE), after("rest", QUIET)]);
    } else own.parts = own.parts.map((one) => (one.name === "stop" ? stop(one, "right") : one));
  }), CUT);

export const rangeSlider = ({ compose, facts }) =>
  withOpen(rails(compose["range-slider"], facts, "range-slider", ["start-handle", "end-handle"], (own) => {
    Object.assign(part(own, "before").style, {
      left: -CORNER,
      width: amount("start", CORNER - GAP),
    });
    Object.assign(part(own, "active").style, {
      left: amount("start", GAP),
      right: amount("rest", GAP),
    });
    Object.assign(part(own, "after").style, {
      left: amount("value", GAP),
      right: -CORNER,
    });
    if (stepped(own))
      marked(own, [before("start", QUIET), between(ACTIVE), after("rest", QUIET)]);
    else
      own.parts = own.parts.map((one) =>
        one.name === "stop" ? stop(one, "right") : one.name === "start" ? stop(one, "left") : one,
      );
  }), CUT);

/// A wavy line lies flat near both ends: the library's `waveAmplitudeRampProgressMin` and `Max`.
const WAVES = ["above:0.1", "!above:0.9"];
const isWavy = ({ only = [] }) => only.includes("variant:wavy");
/// The end of the waves in `compose` to the one here.
const ramped = (root) => {
  for (const one of root.parts.filter(isWavy))
    one.only = one.only.map((condition) => condition.replace("above:0.9499", "above:0.9"));
};

/// The wave of a bar: half a wavelength from a trough to a crest is one curve, whose control
/// points are level with its ends and 0.48 of its length away from them. A bar of up to
/// 4000dp is full of waves; a wider one ends without them. The waves are longer where whole ones of 40dp leave a rest of the bar (`adjustedWavelength`).
/// https://github.com/material-components/material-components-android/blob/1.14.0/lib/java/com/google/android/material/progressindicator/LinearDrawingDelegate.java
const WAVE = { length: 40, swing: 3, middle: 5, stroke: 4, smooth: 0.48, count: 100 };
export function materialWave() {
  const { length, swing, middle, stroke, smooth, count } = WAVE;
  const half = length / 2;
  const mix = (from, to, at) => from + (to - from) * at;
  const split = (points, at) => {
    const next = points.slice(1).map((to, index) => mix(points[index], to, at));
    return next.length ? [...split(next, at), points.at(-1)] : points;
  };
  const xs = [0, half * smooth, half * (1 - smooth), half];
  const ys = [1, 1, -1, -1].map((side) => middle + side * swing);
  // The line starts after its round end: the first curve without its first piece.
  let [low, high] = [0, 1];
  while (high - low > 1e-9) {
    const at = (low + high) / 2;
    if (split(xs, at)[0] < stroke / 2) low = at;
    else high = at;
  }
  const [first, level] = [xs, ys].map((points) =>
    split(points, low).map((value) => Math.round(value * 1000) / 1000),
  );
  const pairs = first.map((x, at) => `${x} ${level[at]}`);
  const later = Array.from({ length: count * 2 - 1 }, (_, at) => {
    const side = at % 2 ? -1 : 1;
    const [near, far] = [half * smooth, half * (1 - smooth)];
    return `c${near} 0 ${far} ${side * 2 * swing} ${half} ${side * 2 * swing}`;
  });
  return {
    viewBox: `0 0 ${length * count} ${middle * 2}`,
    d: `M${pairs[0]}C${pairs.slice(1).join(" ")}${later.join("")}`,
    stroke,
    stretch: true,
    source: "drawn",
  };
}

/// The length of one wave in a bar as long as the box around it.
const oneWave = () => {
  const dimension = (value, unit) => ({ kind: "dimension", value, unit });
  const [bar, wave] = [dimension(100, "percent"), dimension(WAVE.length, "dp")];
  const waves = { kind: "round", strategy: "down", value: bar, step: wave };
  return [bar, wave, { kind: "invert", value: { kind: "max", values: [wave, waves] } }];
};
const times = (count, factors) => ({ kind: "product", factors: [{ kind: "number", value: count }, ...factors] });
const calculated = (expression) => ({ kind: "lengthExpression", expression });
/// The line of a wave: as many waves as its picture has. A longer wave still begins after the
/// round end of the line.
function waveLine() {
  const cap = WAVE.stroke / 2;
  const begin = { kind: "dimension", value: cap, unit: "dp" };
  return {
    position: "absolute",
    top: 0,
    left: calculated({ kind: "sum", terms: [begin, times(-cap / WAVE.length, oneWave())] }),
    width: calculated(times(WAVE.count, oneWave())),
    height: 2 * WAVE.middle,
  };
}

/// The bar ends at its value, ends included.
export function progressBar({ compose, facts }) {
  const entry = clone(compose["progress-bar"]);
  const { root } = entry;
  const [filled, , rest] = facts.probe("progress-bar", "row").filter(([, length]) => length > 2);
  const { width } = facts.size("progress-bar");
  agrees(0.4 * width, filled[0] + filled[1], "the end of the bar");
  for (const one of root.parts.filter(({ name }) => name === "indicator"))
    one.style.width = amount("value", 0);
  part(root, "track").style.left = amount(
    "value",
    agrees(4, rest[0] - 0.4 * width, "the gap after the bar"),
  );
  ramped(root);
  agrees(2 * WAVE.middle, facts.size("progress-bar.wavy").height, "the height of a wave");
  const wave = part(root, "wave");
  // A cut in the middle of the round end has its area.
  const cap = WAVE.stroke / 2;
  const shown = (cap * Math.PI) / 4 - cap;
  wave.style.width = amount("value", shown);
  // The box of the line is as long as the whole bar, though the value cuts it.
  const line = { ...part(wave, "line"), style: waveLine(), glyph: "materialWave" };
  const whole = { times: "whole", percent: 100, dp: -shown };
  wave.parts = [{ name: "bar", style: { position: "absolute", top: 0, left: 0, height: "100%", width: whole }, parts: [line] }];
  entry.open = [
    ...entry.open.filter((one) => !one.if.includes("variant:wavy")),
    {
      if: ["variant:wavy", ...WAVES],
      what: "The round end of the wave",
    },
  ];
  return entry;
}

/// The first shape of a loading indicator is 33dp wide in Compose and a little wider here.
const COMPOSE_SHAPE = 33;
function larger(root, facts) {
  const { width: box } = facts.size("progress-ring.morphing-indeterminate");
  const marks = facts
    .probe("progress-ring.morphing-indeterminate", "row")
    .filter(([, , paint]) => paint !== "#00000000");
  const [start, end] = [marks[0][0], marks.at(-1)[0] + marks.at(-1)[1]];
  const share = (end - start) / COMPOSE_SHAPE;
  const shape = root.parts.find((one) => one.glyph === "loadingFirst");
  shape.style.inset = Math.round(-50 * box * (share - 1)) / 100;
}

/// The line of a wavy ring swings from the middle of the track inwards, by twice 1.6dp. As
/// many whole waves of at least 15dp as fit stand on the ring.
const RING_WAVE = { count: 9, inner: 18.8, outer: 22 };

/// The ring stands in a box that leaves 4dp free on each side.
export function progressRing({ compose, facts }) {
  const entry = clone(compose["progress-ring"]);
  const { width } = facts.size("progress-ring");
  const [first] = facts
    .probe("progress-ring", "column")
    .filter(([, , paint]) => paint !== "#00000000");
  const room = agrees(4, first[0], "the room around the ring");
  // The round ends of an arc count to its length, so its middle line starts and ends earlier.
  const { stroke } = part(entry.root, "indicator").arc;
  const plain = (one) =>
    ["track", "indicator"].includes(one.name) &&
    one.only.includes("!variant:wavy|morphing|morphing-contained");
  entry.root.style.square = width;
  ramped(entry.root);
  for (const one of entry.root.parts.filter((one) => plain(one) || isWavy(one))) {
    if (plain(one)) one.style = { ...one.style, inset: room };
    if (one.arc.wave) one.arc.wave = RING_WAVE;
    const share = (length) =>
      Math.round((length / (Math.PI * (one.arc.size - stroke))) * 1e4) / 1e4;
    const [end, gap] = [share(stroke / 2), share(stroke / 2 + 4)];
    Object.assign(
      one.arc,
      one.name === "track"
        ? { from: { times: "value", plus: gap }, to: 1 - gap }
        : { from: end, to: { times: "value", plus: -end } },
    );
  }
  larger(entry.root, facts);
  return entry;
}
