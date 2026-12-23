// The marks of a slider's steps in both designs of the library. It draws no more of them than
// the track has room for: `BaseSlider.maybeCalculateTicksCoordinates` divides the track into the
// steps, or into as many parts of at least `mtrl_slider_tick_min_spacing` as fit when those are
// fewer. The marks stand on that division then, not on the steps.
import { rule } from "./shared.mjs";

/// The least room between two marks.
const SPACING = 8;

const inked = ([background, disabled]) => ({
  style: { background },
  when: [rule(["disabled"], { background: disabled })],
});

/// The marks over the whole track: one at the start of each part, and one at the end.
function marks(size, colors) {
  const { style, when } = inked(colors);
  const dot = { style: { square: size, borderRadius: size / 2, ...style }, when };
  return [
    {
      name: "marks",
      style: {
        position: "absolute",
        left: -size / 2,
        width: "100%",
        height: size,
        display: "grid",
        gridColumnMinimum: SPACING,
        overflow: "hidden",
      },
      parts: [
        { name: "from", ...dot },
        { name: "step", repeat: "steps", ...dot },
      ],
    },
    { name: "to", ...dot, style: { position: "absolute", right: -size / 2, ...dot.style } },
  ];
}

/// The marks of a part of the track in their colors, `top` below the edge of the rail. The part
/// goes on for `cap` past the end of the track and stops `gap` before the middle of a handle.
export function stepMarks({ size, top, cap, gap }) {
  const box = { position: "absolute", height: size };
  const all = (side, share, parts) => ({
    name: "track",
    style: { ...box, top: 0, [side]: cap, width: { times: `whole-${share}`, percent: 100, dp: gap - cap } },
    parts,
  });
  const cut = (only, style, parts) => ({
    name: "steps",
    only: ["!is:steps=0", ...only],
    style: { ...box, top, overflow: "hidden", ...style },
    parts: [parts],
  });
  const line = (number, plus) => ({ times: number, percent: 100, plus });
  const upTo = (number, parts, only = [`has:${number}`]) =>
    cut(only, { left: -cap, width: line(number, cap - gap) }, all("left", number, parts));
  const after = (rest, parts, only = []) =>
    cut(only, { right: -cap, width: line(rest, cap - gap) }, all("right", rest, parts));
  return {
    before: (number, colors) => upTo(number, marks(size, colors)),
    after: (rest, colors) => after(rest, marks(size, colors)),
    /// Between the start of the choice and its end: what of it lies after the one and before the other.
    between: (colors) =>
      after("start-rest", [{ ...upTo("value", marks(size, colors), []), style: { ...upTo("value", []).style, top: 0 } }]),
  };
}
