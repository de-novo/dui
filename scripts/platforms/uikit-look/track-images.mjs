// Images of an application on the track of a slider and in place of its thumb. With an image on its
// track the slider of iOS 26 has its older round thumb, which moves over a shorter track.
import { round } from "../look-facts.mjs";

const TRACKS = "slot:filled-image|track-image";
const THUMB = "slot:thumb-image";
const EXAMPLE = "slider.track-images";
/// A slider without images and with its own thumb.
export const OWN_THUMB = [`!${THUMB}`, `!${TRACKS}`, "!has:no-thumb"];

/// How high a slider with images on its track is.
export const imageHeight = (facts) => ({ if: [TRACKS], style: { height: facts.frame(EXAMPLE).height } });

/// The images of the track. They keep their height, and the one for what is filled ends under the
/// thumb.
function tracks(facts) {
  const { trackRect: track, thumbRect: thumb } = facts.case(EXAMPLE).parts;
  const row = { position: "absolute", top: 0, height: 2 * track.y + track.height, alignItems: "center" };
  const image = (slot, place) => ({ name: slot, only: [`slot:${slot}`], style: { ...row, ...place }, slot });
  return [
    image("track-image", { left: track.x, right: track.x }),
    {
      name: "filled",
      only: ["slot:filled-image"],
      style: { ...row, left: 0, right: thumb.width },
      parts: [{ name: "filled-image", style: { alignItems: "center", shrink: 0, marginStart: track.x, width: { times: "value", percent: 100, plus: round(thumb.width / 2 - track.x) } }, slot: "filled-image" }],
    },
  ];
}

/// The older thumb: a white disc and its shadow, which the picture shows under it.
function olderThumb(facts) {
  const { height } = facts.frame(EXAMPLE);
  const { thumbRect: thumb } = facts.case(EXAMPLE).parts;
  // Its edge is soft, so the picture shows a whole point more than what is half covered.
  const { height: inked, y } = facts.case(EXAMPLE).scenes.dark.measured.thumb;
  const size = Math.ceil(inked);
  const top = round(y - (size - inked) / 2);
  return {
    name: "older-thumb",
    only: [TRACKS, `!${THUMB}`],
    style: { position: "absolute", left: 0, right: thumb.width, top: 0, height },
    parts: [{ name: "disc", style: { position: "absolute", left: { times: "value", percent: 100, plus: (thumb.width - size) / 2 }, top, width: size, height: size, borderRadius: size / 2, background: "#ffffff", boxShadow: "0px 3px 8px 0px #00000026, 0px 0px 1px 0px #0000000a" } }],
  };
}

/// An image in place of the thumb, which moves over the width less its own.
const thumbImage = {
  name: "thumb-place",
  only: [THUMB],
  style: { position: "absolute", left: 0, right: 0, top: 0, height: "fill", alignItems: "center" },
  parts: [
    { name: "before", style: { flexBasis: 0, grow: { times: "value" } } },
    { name: "thumb-image", style: { shrink: 0 }, slot: "thumb-image" },
    { name: "after", style: { flexBasis: 0, grow: { times: "rest" } } },
  ],
};

export const sliderImages = (facts) => [...tracks(facts), olderThumb(facts), thumbImage];

/// The track of a slider without a thumb: a little higher, and filled up to the value itself.
export function thumbless(facts) {
  const { trackRect: track } = facts.case("slider.no-thumb").parts;
  const bar = { top: track.y, height: track.height, borderRadius: track.height / 2 };
  return { track: { if: ["has:no-thumb"], style: bar }, space: { if: ["has:no-thumb"], style: { right: 0 } }, fill: { if: ["has:no-thumb"], style: { ...bar, width: { times: "value", percent: 100 } } } };
}
