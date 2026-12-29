// A slider with pictures of the application: its thumb, and the track before and after it; and the
// slider without a thumb. UIKit stretches a picture of the track to its place and keeps its height.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { apart, chosen } from "./shared.mjs";

const at = (name) => `slider.${name}`;
const TRACKS = "slot:start-track|end-track";
const OWN = "slot:start-track|end-track|thumb or has:no-thumb";
/// The slider as UIKit draws it by itself.
export const PLAIN_SLIDER = ["!slot:start-track|end-track|thumb", "!has:no-thumb"];

const middle = (height) => ({ top: "50%", marginTop: -height / 2, height });
const VALUE = { times: "value", percent: 100 };
/// A part of the track up to the value, or from there on. Where it ends lies under the thumb.
const before = (inset) => ({ position: "absolute", left: inset, width: { ...VALUE, plus: 0 - inset } });
const after = (inset) => ({ position: "absolute", left: VALUE, right: inset });

/// The round thumb of a slider whose track has pictures: a circle in a square of its own, which
/// moves over the width less its own.
function thumb(facts) {
  const { thumbRect: box } = facts.case(at("start-picture")).parts;
  const circle = facts.probe(at("start-picture"), "thumb");
  const size = circle.height;
  return {
    name: "round-thumb",
    only: [TRACKS, "!slot:thumb"],
    style: { position: "absolute", left: { ...VALUE, plus: { times: "value", by: -box.width } }, width: box.width, ...middle(box.height) },
    parts: [{ name: "circle", style: { position: "absolute", left: round((box.width - size) / 2), top: round(circle.y - box.y), width: size, height: size, borderRadius: size / 2, background: chosen("controlThumbColor", "$sliderThumb") } }],
  };
}

export function ownRail(facts, height) {
  const { trackRect: legacy } = facts.case(at("start-picture")).parts;
  const { trackRect: usual } = facts.case(at("thumb-picture")).parts;
  const { trackRect: bare } = facts.case(at("thumbless")).parts;
  apart(facts, "sliderEndTrack", at("start-picture"), "empty", "color");
  const inset = legacy.x;
  const picture = (name, place) => ({ name, only: [`slot:${name}`], slot: name, style: { ...place, top: 0, bottom: 0, alignItems: "center" } });
  // The track that UIKit draws itself where the application gives no picture. It is thinner beside a
  // picture, and as long as the slider without one.
  const drawn = (name, slot, place, background, corners) => ({
    name,
    only: [`!slot:${slot}`],
    style: { ...place(0), ...middle(usual.height), background, ...corners(usual.height / 2) },
    when: [
      { if: [TRACKS], style: { ...place(inset), ...middle(legacy.height), ...corners(legacy.height / 2) } },
      { if: ["has:no-thumb"], style: { ...middle(bare.height), ...corners(bare.height / 2) } },
    ],
  });
  const starts = (radius) => ({ borderRadius: [radius, 0, 0, radius] });
  const ends = (radius) => ({ borderRadius: [0, radius, radius, 0] });
  return {
    name: "own-rail",
    only: [OWN],
    style: { position: "relative", height, grow: 1, shrink: 1, minWidth: 0 },
    parts: [
      drawn("own-empty", "end-track", after, chosen("controlTrackColor", "$sliderTrack"), ends),
      drawn("own-fill", "start-track", before, "$sliderFill", starts),
      { name: "own-fill-end", only: ["has:no-thumb", "!slot:start-track"], style: { ...before(0), ...middle(bare.height), borderRadius: bare.height / 2, background: "$sliderFill" } },
      picture("end-track", after(inset)),
      picture("start-track", before(inset)),
      thumb(facts),
      // The picture of the thumb moves over the width less its own, which only the layout knows.
      { name: "own-thumb", only: ["slot:thumb"], slot: "thumb", style: { position: "absolute", left: VALUE, top: 0, bottom: 0, alignItems: "center", transform: { kind: "transforms", operations: [{ translate: { x: { value: { times: "value", by: -100 }, unit: "percent" }, y: { value: 0, unit: "dp" } } }] } } },
    ],
  };
}

export const SLIDER_PICTURES_OPEN = [
  { if: ["slot:start-track", "slot:end-track"], what: "The height of a slider whose track is all pictures: UIKit makes it as high as the thumb" },
  { if: ["has:no-thumb", TRACKS], what: "Pictures of the track of a slider without a thumb, which the UIKit host has not measured" },
];
