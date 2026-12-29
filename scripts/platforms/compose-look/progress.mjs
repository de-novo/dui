// The progress indicators of the `compose` look: the straight and the round one, their wavy
// forms, and the loading indicator, whose shape turns into another one as the value grows.
import { outline } from "./shapes.mjs";
import { android } from "../../../adapters/native-map/rust.mts";
const { answer, clone, frame, middle } = android.compose;

const KNOWN = ["has:value", "!indeterminate"];
const WAVY = "variant:wavy";
const MORPHING = "variant:morphing|morphing-contained";
/// The wave stands still near both ends: `WavyProgressIndicatorDefaults.indicatorAmplitude`
/// answers 0 up to 0.1 and from 0.95 on, and an app can keep it still everywhere (`flat`).
const WAVES = ["above:0.1", "!above:0.9499", "!has:flat"];
const calm = (one) => [
  { ...one, only: [...one.only, WAVY, "!above:0.1"] },
  { ...one, only: [...one.only, WAVY, "above:0.9499"] },
  { ...one, only: [...one.only, WAVY, "above:0.1", "!above:0.9499", "has:flat"] },
];

/// The colors and sizes of a progress indicator from `ProgressIndicatorDefaults`.
function progress(facts, tokens, id) {
  const read = (pick) => answer(facts, id, pick).light;
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  return { read, indicator: color("indicator"), track: color("track"), gap: read((one) => one.gap) };
}

const BAR_WAVE = "progress-bar.wavy-compose";
/// The swings of the drawn wave: enough for a bar of 2400 dp.
const SWINGS = 60;

/// The wave of a linear indicator (progress-bar.wavy-compose-light@2x): parabolas half a
/// wavelength wide, whose middle line reaches from one stroke's half to the other's. It starts
/// after the round end of the stroke, like the straight indicator.
function wave(facts) {
  const { wavelength, strokeWidth: stroke } = answer(facts, BAR_WAVE, (one) => one).light;
  const { height } = facts.cases[BAR_WAVE].geometry.frame;
  const [half, middle, swing] = [wavelength / 2, height / 2, (height - stroke) / 2];
  // The control point of a parabola lies twice as far out as its top.
  const [start, top] = [stroke / 2, middle + swing * 2];
  const at = start / half;
  const mix = (from, to) => Math.round((from + (to - from) * at) * 1000) / 1000;
  const [first, second] = [[mix(0, half / 2), mix(middle, top)], [mix(half / 2, half), mix(top, middle)]];
  const from = `${start} ${mix(first[1], second[1])}`;
  return { viewBox: `0 0 ${wavelength * SWINGS} ${height}`, d: `M${from}Q${second.join(" ")} ${half} ${middle}${`t${half} 0`.repeat(SWINGS * 2 - 1)}`, stroke, source: "measured" };
}

/// A linear indicator with round caps (`LinearStrokeCap`): the indicator runs from the start
/// to the value, its cap past it; a gap (`LinearIndicatorTrackGapSize`); the track to the end;
/// and a stop dot (`LinearTrackStopIndicatorSize`) at the end of the track. A wavy one is
/// higher, with the same track in its middle.
export function progressBar(base, facts, tokens) {
  const { read, indicator, track, gap } = progress(facts, tokens, "progress-bar-compose");
  const height = facts.cases["progress-bar-compose"].geometry.frame.height;
  const tall = facts.cases[BAR_WAVE].geometry.frame.height;
  const cap = read((one) => one.strokeCap) === "round" ? height / 2 : 0;
  const stop = read((one) => one.stopIndicatorSize);
  const piece = (name, style, top = 0) => ({ name, only: KNOWN, style: { position: "absolute", top, ...style }, when: [{ if: [WAVY], style: { top: top + (tall - height) / 2 } }] });
  const round = { height, borderRadius: cap };
  const active = piece("indicator", { ...round, left: 0, width: { times: "value", percent: 100, plus: cap }, background: indicator });
  const waving = {
    name: "wave",
    only: [...KNOWN, WAVY, ...WAVES],
    // The wave runs on under the cut: a cut in the middle of the cap has the cap's area.
    style: { position: "absolute", top: 0, left: 0, height: tall, width: { times: "value", percent: 100, plus: (cap * Math.PI) / 4 }, overflow: "hidden", color: indicator },
    parts: [{ name: "line", style: { width: answer(facts, BAR_WAVE, (one) => one.wavelength).light * SWINGS, height: tall }, glyph: "progressWave" }],
  };
  return {
    ...clone(base),
    source: "measured",
    open: [...base.open, { if: [WAVY, ...WAVES], what: "The round end of the wave, which follows the width of the bar" }],
    root: {
      name: "bar",
      style: { height, minWidth: base.root.style.minWidth, width: "fill" },
      when: [{ if: [WAVY], style: { height: tall } }],
      parts: [
        { ...active, only: [...KNOWN, `!${WAVY}`] },
        ...calm(active),
        waving,
        piece("track", { ...round, left: { times: "value", percent: 100, plus: cap + gap }, right: 0, background: track }),
        piece("stop", { right: (height - stop) / 2, square: stop, borderRadius: stop / 2, background: indicator }, (height - stop) / 2),
      ],
    },
  };
}

/// The wave of a circular indicator, traced in progress-ring.wavy-compose-most-light@2x: the
/// middle of the stroke swings between these radii, as often as whole waves fit on the ring.
const RING_WAVE = { inner: 18.95, outer: 21.5 };

/// The arcs of a circular indicator with round caps: from the top to the value, then the track
/// (`circularDeterminateTrackColor`) around the rest, a gap (`CircularIndicatorTrackGapSize`)
/// between their caps at both ends.
function arcs(facts, tokens, id) {
  const { read, indicator, track, gap } = progress(facts, tokens, id);
  const size = facts.cases[id].geometry.frame.width;
  const stroke = read((one) => one.strokeWidth);
  const length = Math.PI * (size - stroke);
  // The caps stand half a stroke past each end, so the ends are a gap and a stroke apart.
  const apart = Math.round(((gap + stroke) / length) * 10000) / 10000;
  const arc = (name, color, from, to, wave) => ({ name, only: KNOWN, style: { inset: 0, color }, arc: { size, stroke, from, to, round: true, ...(wave && { wave }) } });
  const active = (wave) => arc("indicator", indicator, 0, { times: "value" }, wave);
  return { size, length, active, track: arc("track", track, { times: "value", plus: apart }, 1 - apart) };
}

/// The first shape of a loading indicator without a value, as the first frame shows it
/// (progress-ring.morphing-compose-indeterminate-light@2x): smaller, so that no shape leaves
/// the box while it turns, and a quarter turn round.
const FIRST = { size: 33, style: { inset: 0, transform: { rotate: 90 } } };

/// The shape of a loading indicator. With a value it goes from the first shape to the second
/// and turns half a circle back (progress-ring.morphing-compose-known and -full).
function loading(facts, tokens) {
  const id = "progress-ring.morphing-compose-known";
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const shape = (more) => ({ name: "shape", ...more, style: { inset: 0, color: color("indicator"), ...more.style }, when: [{ if: ["variant:morphing-contained"], style: { color: color("containedIndicator") } }] });
  return {
    size: facts.cases[id].geometry.frame.width,
    parts: [
      { name: "disc", only: ["variant:morphing-contained"], style: { inset: 0, borderRadius: 9999, background: color("containedContainer") } },
      shape({ only: [MORPHING, ...KNOWN], style: { transform: { rotate: { times: "value", by: -180 } } }, morph: { from: "loadingStart", to: "loadingEnd", at: { times: "value" } } }),
      shape({ only: [MORPHING, "indeterminate"], style: FIRST.style, glyph: "loadingFirst" }),
    ],
  };
}

export function progressRing(base, facts, tokens) {
  const plain = arcs(facts, tokens, "progress-ring-compose");
  const wavy = arcs(facts, tokens, "progress-ring.wavy-compose");
  const morphing = loading(facts, tokens);
  const { wavelength } = answer(facts, "progress-ring.wavy-compose", (one) => one).light;
  const wave = { count: Math.round(wavy.length / wavelength), ...RING_WAVE };
  const of = (one, ...only) => ({ ...one, only: [...one.only, ...only] });
  const other = `!variant:wavy|${MORPHING.split(":")[1]}`;
  return {
    ...clone(base),
    source: "measured",
    open: [
      ...base.open.map((one) => (one.if.includes("indeterminate") ? { ...one, if: [...one.if, `!${MORPHING}`] } : one)),
      { if: ["indeterminate", MORPHING], what: "The change of the shape into the next ones is motion" },
    ],
    root: {
      name: "ring",
      style: { square: plain.size },
      when: [{ if: [WAVY], style: { square: wavy.size } }, { if: [MORPHING], style: { square: morphing.size } }],
      parts: [
        of(plain.track, other), of(plain.active(), other),
        of(wavy.track, WAVY), ...calm(wavy.active()), of(wavy.active(wave), WAVY, ...WAVES),
        ...morphing.parts,
      ],
    },
  };
}

/// The disc over a page that refreshes: with an arc, or with the loading indicator's shape.
export function refreshIndicator(base, facts, tokens) {
  const id = "refresh-indicator.morphing-compose-indeterminate";
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const { width: square } = frame(facts, id, "disc");
  const entry = clone(base);
  const disc = entry.root.parts.find((one) => one.name === "disc");
  // The disc keeps its lower edge where the other one has it (row 80 of the picture at 1x).
  const top = disc.style.top + disc.style.square - square;
  const morphing = {
    name: "loading",
    only: ["indeterminate", "variant:morphing"],
    style: { position: "absolute", top, left: middle(-square / 2), square, borderRadius: 9999, background: color("container"), color: color("indicator") },
    parts: [{ name: "shape", style: FIRST.style, glyph: "loadingFirst" }],
  };
  disc.only.push("!variant:morphing");
  entry.root.parts.push(morphing);
  entry.open[0].if.push("!variant:morphing");
  entry.open.push({ if: ["indeterminate", "variant:morphing"], what: "The change of the shape into the next ones is motion" });
  return { ...entry, source: "measured" };
}

/// The shapes as glyphs: Material's own curves, at the size Compose draws them.
export function progressShapes(facts) {
  const { size: box, indicatorSize, determinate, indeterminate } = answer(facts, "progress-ring.morphing-compose-known", (one) => one).light;
  const glyph = (curves, size = indicatorSize) => ({ viewBox: `0 0 ${box} ${box}`, d: outline(curves, size, box), source: "measured" });
  return { progressWave: wave(facts), loadingStart: glyph(determinate.from), loadingEnd: glyph(determinate.to), loadingFirst: glyph(indeterminate.from, FIRST.size) };
}
