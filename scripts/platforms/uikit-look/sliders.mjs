// The slider: its track and thumb, the ticks under it, and what stands at its ends.
import { round, uikitChosen as chosen, opacity, uikitSeen as seen, uikitText as text, uikitTinted as tinted } from "../../../target/look-tools/look-facts.cjs";
import { PLAIN_SLIDER, SLIDER_PICTURES_OPEN, ownRail } from "./slider-pictures.mjs";

const end = ({ x, width }) => x + width;

/// The space from what stands at the start to the track: of a picture, as UIKit gives it, and
/// of a text, as SwiftUI does.
function spaces(facts) {
  const [, first] = facts.case("slider.images").parts.pictures;
  const [, bar] = facts.probe("slider.images", "bar");
  const word = facts.probe("slider.labels", "words.minimum");
  const [, , track] = facts.probe("slider.labels", "bar");
  return { picture: round(bar[0] - first.x - first.width), word: Math.round(track[0] - end(word) - word.x) };
}

/// The part of the track between the thumb and the value from which it counts, when the
/// application gives one, or the start.
function fills(bar, half, background) {
  // `right` counts from the end of the thumb's space, half a thumb before the end of the track.
  const from = (name) => ({ times: name, percent: 100, plus: half });
  const to = (name) => ({ times: name, percent: 100, plus: -half });
  const part = (name, only, place) => ({ name, only, style: { ...bar, ...place, background } });
  return [
    part("fill", ["!has:neutral"], { left: 0, width: { times: "value", percent: 100, plus: half } }),
    part("fill-after", ["has:neutral", "above:neutral"], { left: from("neutral"), right: to("rest") }),
    part("fill-before", ["has:neutral", "!above:neutral"], { left: from("value"), right: to("neutral-rest") }),
  ];
}

/// The marks under the track: those with places of their own, and a number of them at equal
/// steps. A place counts along the way of the thumb.
function ticks(facts, { width: thumb }) {
  const runs = facts.probe("slider.ticks", "ticks");
  const tick = facts.probe("slider.ticks", "tick");
  const { width } = facts.frame("slider.ticks");
  const [first, last] = [runs[0], runs.at(-1)];
  const row = { position: "absolute", top: tick.y, height: tick.height };
  const dot = { width: tick.width, height: tick.height, borderRadius: tick.height / 2, background: facts.color("sliderTick", "slider.ticks", "tick", "color") };
  const places = {
    name: "tick-places",
    only: ["has:mark-after-1"],
    style: { ...row, left: 0, right: thumb },
    parts: [{ name: "tick", repeat: "each:mark-after", style: { position: "absolute", left: { times: "each", percent: 100, plus: first[0] }, ...dot } }],
  };
  const even = {
    name: "ticks",
    only: ["has:tickMarks"],
    style: { ...row, left: first[0], right: round(width - last[0] - last[1]) },
    parts: [
      {
        name: "space",
        repeat: "tickMarks",
        style: { alignItems: "center", grow: 1, shrink: 1, flexBasis: 0 },
        when: [{ if: ["last"], style: { grow: 0, flexBasis: tick.width } }],
        parts: [{ name: "tick", style: dot }],
      },
    ],
  };
  return [places, even];
}

/// Under the thumb, one point down and as soft as ten: met in light, in dark and in an inactive
/// window to two steps of 255.
const THUMB_SHADOW = "0px 1px 10px 0px #00000024";

/// The track UIKit's `trackRect` gives, filled up to the thumb, and the thumb at `thumbRect`,
/// which moves over the width less its own.
function rail(facts, height) {
  const { trackRect: track, thumbRect: thumb } = facts.case("slider").parts;
  // A tenth of white or black: over the black window of an iPhone it is #1a1a1a, and #353535 over
  // the #1e1e1e of a Mac.
  facts.add("sliderTrack", { light: "#0000001a", dark: "#ffffff1a", source: "measured" });
  const bar = { position: "absolute", top: track.y, height: track.height, borderRadius: track.height / 2 };
  return {
    name: "rail",
    only: PLAIN_SLIDER,
    style: { position: "relative", height, grow: 1, shrink: 1, minWidth: 0 },
    parts: [
      ...ticks(facts, thumb),
      { name: "track", style: { ...bar, left: 0, right: 0, background: chosen("controlTrackColor", "$sliderTrack") } },
      {
        name: "space",
        style: { position: "absolute", left: 0, right: thumb.width, top: 0, height },
        parts: [
          ...fills(bar, thumb.width / 2, facts.color("sliderFill", "slider", "filled", "color")),
          {
            name: "thumb",
            style: { position: "absolute", left: { times: "value", percent: 100 }, top: thumb.y, width: thumb.width, height: thumb.height, borderRadius: thumb.height / 2, boxShadow: THUMB_SHADOW, background: chosen("controlThumbColor", facts.color("sliderThumb", "slider", "thumb", "color")) },
          },
        ],
      },
    ],
  };
}

/// The most that a slider takes of the height of a row, which is as high as one with a text.
const IN_ROW = 20;

export function slider(facts) {
  const { height } = facts.frame("slider");
  const space = spaces(facts);
  const dimmed = seen(facts, "slider-disabled", "filled").color;
  const filled = seen(facts, "slider", "filled").color;
  const icon = tinted(facts, "sliderIcon", "slider.images", "icon");
  return {
    source: "slider",
    defaults: { value: 0 },
    open: [
      ...SLIDER_PICTURES_OPEN,
      { if: ["slot:minimum-label|maximum-label", "inactive"], what: "SwiftUI keeps the fill of its slider colored in an inactive window; the gray of UIKit's is drawn" },
    ],
    root: {
      name: "root",
      source: "measured",
      style: { alignItems: "center", width: "fill", height },
      when: [
        { if: ["disabled"], style: { opacity: opacity(filled, dimmed, facts.system.window.light) } },
        // In a row of a list the thumb reaches into the space around the content of the row.
        { if: ["has:inRow"], style: { height: IN_ROW } },
      ],
      parts: [
        { name: "minimum-image", style: { marginEnd: space.picture, color: icon }, slot: "minimum-image" },
        text("minimum-label", "minimum-label", { marginEnd: space.word, color: "$label" }),
        rail(facts, height),
        ownRail(facts, height),
        text("maximum-label", "maximum-label", { marginStart: space.word, color: "$label" }),
        { name: "maximum-image", style: { marginStart: space.picture, color: icon }, slot: "maximum-image" },
      ],
    },
  };
}
