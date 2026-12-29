import { android } from "../../../adapters/native-map/rust.mts";
// The marks of a slider's steps in both designs of the library. It draws no more of them than
// the track has room for: `BaseSlider.maybeCalculateTicksCoordinates` divides the track into the
// steps, or into as many parts of at least `mtrl_slider_tick_min_spacing` as fit when those are
// fewer. The marks stand on that division then, not on the steps.
const { rule } = android.material;

/// The least room between two marks.
const SPACING = 8;

const inked = ([background, disabled]) => ({
  style: { background },
  when: [rule(["disabled"], { background: disabled })],
});

const divided = (size) => ({ width: "100%", height: size, display: "grid", gridColumnMinimum: SPACING, overflow: "hidden" });

/// The marks over the whole track: one at the start of each part, and one at the end.
function marks(size, colors) {
  const { style, when } = inked(colors);
  const dot = { style: { square: size, borderRadius: size / 2, ...style }, when };
  return [
    {
      name: "marks",
      style: { position: "absolute", left: -size / 2, ...divided(size) },
      parts: [
        { name: "from", ...dot },
        { name: "step", repeat: "steps", ...dot },
      ],
    },
    { name: "to", ...dot, style: { position: "absolute", right: -size / 2, ...dot.style } },
  ];
}

/// A part that holds no placed ones, so that these are placed in what is around it.
const FLAT = { position: "static", shrink: 0 };

/// The same marks, each drawn whole or not at all. The middle of its place in the division is
/// the anchor of a mark, which is not drawn when something cuts that point off.
function wholeMarks(size, colors) {
  const { style, when } = inked(colors);
  const place = (name, more = {}) => ({
    name,
    ...more,
    style: { ...FLAT, width: size, height: size, alignItems: "center", justifyContent: "center", anchorScope: "all" },
    parts: [
      { name: "middle", style: { square: 0, anchorName: "--mark" } },
      {
        name: "mark",
        style: { position: "absolute", placementAnchor: "--mark", placementArea: "span-all", square: size, borderRadius: size / 2, ...style },
        when,
      },
    ],
  });
  return [
    { name: "marks", style: { ...FLAT, marginStart: -size / 2, ...divided(size) }, parts: [place("from"), place("step", { repeat: "steps" })] },
    place("to"),
  ];
}

/// The marks of a part of the track in their colors, `top` below the edge of the rail. The part
/// goes on for `cap` past the end of the track and stops `gap` before the middle of a handle.
export function stepMarks({ size, top, cap, gap }) {
  const box = { position: "absolute", height: size };
  const line = (number, plus) => ({ times: number, percent: 100, plus });
  /// The whole track, as wide as the part says that has this share of it.
  const track = (share, style, parts) => ({
    name: "track",
    style: { height: size, width: { times: `whole-${share}`, percent: 100, dp: gap - cap }, ...style },
    parts,
  });
  /// The marks of a part from one end. The part cuts off the middles of the marks outside it. A
  /// mark near its edge goes on for half its size, so what they are placed in is wider by that.
  const half = size / 2;
  const whole = (side, share, colors, only) => {
    const [justifyContent, end, free] = side === "left" ? ["start", "marginStart", "marginEnd"] : ["end", "marginEnd", "marginStart"];
    return {
      name: "steps",
      only: ["!is:steps=0", ...only],
      style: { ...box, top, [side]: -cap, width: line(share, cap - gap + half), direction: "column" },
      parts: [
        {
          name: "room",
          style: { ...FLAT, [free]: half, height: size, overflow: "hidden", justifyContent },
          parts: [track(share, { ...FLAT, [end]: cap }, wholeMarks(size, colors))],
        },
      ],
    };
  };
  /// A part cut out of the track, and so out of the marks at its edges.
  const cut = (side, share, only, more, parts) => ({
    name: "steps",
    only,
    style: { ...box, overflow: "hidden", [side]: -cap, width: line(share, cap - gap), ...more },
    parts: [track(share, { ...box, top: 0, [side]: cap }, parts)],
  });
  return {
    before: (number, colors) => whole("left", number, colors, [`has:${number}`]),
    after: (rest, colors) => whole("right", rest, colors, []),
    /// Between the start of the choice and its end: what of it lies after the one and before the other.
    between: (colors) =>
      cut("right", "start-rest", ["!is:steps=0"], { top }, [cut("left", "value", ["!is:steps=0"], { top: 0 }, marks(size, colors))]),
  };
}
