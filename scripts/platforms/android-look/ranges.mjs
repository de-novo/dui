import { android } from "../../../adapters/native-map/rust.mts";
// Views that show a number as a length.
const { halo, look, rule, tinted } = android.views;

const share = { times: "value", percent: 100 };

export function slider(facts) {
  const [frame, rail] = [facts.size("slider"), facts.drawable("slider", "SeekBar", "progress")];
  const line = facts.run("slider", "column", "$controlTrack");
  const middle = line.start + line.length / 2;
  const across = (id, color) => {
    const { start, length } = facts.run(id, "across", color);
    // The outermost half point on both sides is painted partly.
    return Math.round((length + (start % 1 ? 1 : 0)) / 2) * 2;
  };
  const [rest, pressed, off] = [across("slider", "$accent"), across("slider-pressed", "$accent"), 8];
  const knob = (size) => ({ top: middle - size / 2, marginStart: -size / 2, square: size, borderRadius: size / 2 });
  const track = { position: "absolute", top: line.start, height: line.length, borderRadius: line.length / 2 };
  const reach = 16;
  // Around the open knob of a disabled view the line leaves a gap.
  const gap = off / 2 + 2;
  // `splitTrack="false"` draws the line behind it.
  const whole = "given:trackGap=none";
  return {
    defaults: { value: 0, maximum: 100 },
    ...look({
      name: "root",
      style: { height: frame.height, minHeight: frame.height, width: "fill", minWidth: 128, paddingX: rail.x },
      parts: [
        {
          name: "area",
          style: { grow: 1 },
          parts: [
            { name: "whole", only: ["disabled", whole], style: { ...track, left: 0, right: 0, background: "$controlTrack" } },
            { name: "track", tintFill: true, only: ["!disabled"], style: { ...track, left: 0, right: 0, background: facts.paint("slider", "track", "$controlTrack") } },
            { name: "before", only: ["disabled", `!${whole}`], style: { ...track, left: 0, width: { times: "value", percent: 100, plus: -gap }, background: "$controlTrack" } },
            { name: "after", only: ["disabled", `!${whole}`], style: { ...track, right: 0, left: { times: "value", percent: 100, plus: gap }, background: "$controlTrack" } },
            { name: "fill", only: ["!disabled"], style: { ...track, left: 0, width: share, background: facts.paint("slider", "fill", "$accent") } },
            halo(2 * reach, { top: middle - reach, left: share, marginStart: -reach }),
            {
              name: "thumb",
              style: { position: "absolute", left: share, ...knob(rest), background: tinted("Thumb", facts.paint("slider", "thumb", "$accent")) },
              when: [rule(["disabled"], { ...knob(off), background: "#00000000", border: 2, borderColor: tinted("Thumb", "$control") }), rule(["pressed"], knob(pressed))],
            },
          ],
        },
      ],
    }),
  };
}

export function progressBar(facts) {
  const { height } = facts.size("progress-bar");
  const line = facts.run("progress-bar", "column", "$controlTrack");
  const moving = facts.run("progress-bar-indeterminate", "column", "$accentFaint");
  // A bar without a known end is thinner by the half points at its edges.
  const thin = 3.2;
  if (Math.abs(moving.length - 3) > 0.01) throw new Error("the moving bar has another height");
  const [block] = facts.probe("progress-bar-indeterminate", "row").filter(([, length, paint]) => length > 1 && facts.shows("$accent", paint, "light"));
  const { width } = facts.size("progress-bar-indeterminate");
  const percent = (points) => `${(points / width) * 100}%`;
  const part = (name, only, width, background) => ({ name, only, style: { position: "absolute", left: 0, top: 0, height: line.length, borderRadius: line.length / 2, width, background } });
  return {
    defaults: { maximum: 100 },
    ...look(
      {
        name: "box",
        style: { alignItems: "center", height, minHeight: height, width: "fill" },
        parts: [
          {
            name: "track",
            tintFill: true,
            style: { height: line.length, grow: 1, borderRadius: line.length / 2, background: "$controlTrack", overflow: "hidden" },
            when: [rule(["indeterminate"], { height: thin, borderRadius: 0, background: "$accentFaint" })],
            parts: [{ ...part("secondary", ["has:secondary"], { times: "secondary", percent: 1 }, "$accentFaint"), tintFill: true }, part("fill", ["has:value", "!indeterminate"], share, facts.paint("progress-bar", "fill", "$accent")), { name: "moving", only: ["indeterminate"], style: { position: "absolute", top: 0, bottom: 0, left: percent(block[0]), width: percent(block[1]), background: "$accent" } }],
          },
        ],
      },
      [{ if: ["indeterminate"], what: "The blocks of an unknown progress move; the middle of their first round is drawn" }],
    ),
  };
}

/// The ring of an unknown progress at one moment of its turning.
export function progressRing(facts) {
  const arc = (form, only) => {
    const id = `progress-ring${form}-indeterminate`;
    const { width } = facts.size(id);
    // A pixel at an edge counts by its opacity.
    const painted = facts.probe(id, "row").map(([start, length, paint]) => ({ start, length: (length * parseInt(paint.slice(7) || "ff", 16)) / 255 }));
    const eighth = (value) => Math.round(value * 8) / 8;
    const stroke = eighth(painted.reduce((sum, { length }) => sum + length, 0));
    const solid = painted.reduce((longest, one) => (one.length > longest.length ? one : longest));
    // The rows beside the middle one stand further in: the edge is read a little early.
    const left = Math.round((solid.start - painted[painted.indexOf(solid) - 1].length) * 4) / 4;
    // The ends of the line are square: they go on straight for half its width past the arc.
    const size = width - 2 * left;
    const end = Math.atan(stroke / (size - stroke)) / (2 * Math.PI);
    const turn = (value) => Math.round(value * 1e5) / 1e5;
    return { name: "arc", only, style: { position: "absolute", left, top: left, square: size }, arc: { size, stroke, square: true, from: turn(facts.probe(id, "from") + end), to: turn(facts.probe(id, "to") - end) } };
  };
  const square = (size) => ({ square: facts.size(`progress-ring${size}-indeterminate`).width });
  return look(
    {
      name: "ring",
      style: { ...square(""), color: "$accent" },
      when: [rule(["size:small"], square("-small")), rule(["size:large"], square("-large"))],
      parts: [arc("", ["!size:small|large"]), arc("-small", ["size:small"]), arc("-large", ["size:large"])],
    },
    ["The turning and the changing length of the arc are motion; the middle of the first round is drawn"],
  );
}

export function ratingBar(facts) {
  const sizes = ["", "-small", "-indicator"].map((size) => facts.size(`rating-bar${size}`));
  const inSizes = (style) => [rule(["size:small"], style(sizes[1])), rule(["size:indicator"], style(sizes[2]))];
  const count = 5;
  const star = (name, color, disabled) => ({
    name,
    style: { square: sizes[0].width / count, shrink: 0, color },
    when: [rule(["disabled"], { color: disabled }), ...inSizes(({ width }) => ({ square: width / count }))],
    glyph: "star",
    repeat: "count",
  });
  const filled = ({ width }) => ({ width: { times: "level", by: width / count } });
  // A disabled view dims both layers, also the one below that shows what is not filled.
  facts.paint("rating-bar-disabled", "empty", "$controlFaintest");
  return {
    defaults: { count },
    ...look({
      name: "row",
      style: { height: sizes[0].height },
      when: inSizes(({ height }) => ({ height })),
      parts: [
        star("star", facts.paint("rating-bar", "empty", "$controlDisabled"), "$controlFaintest"),
        { name: "filled", only: ["has:value"], style: { position: "absolute", left: 0, top: 0, bottom: 0, overflow: "hidden", ...filled(sizes[0]) }, when: inSizes(filled), parts: [{ ...star("full", facts.paint("rating-bar", "full", "$accent"), "$accentFaint"), parts: [{ name: "half", style: { position: "absolute", inset: 0 }, glyph: "starHalf" }] }] },
      ],
    }),
  };
}
