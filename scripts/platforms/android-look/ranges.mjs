// Views that show a number as a length.
import { halo, look, rule } from "./shared.mjs";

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
  return {
    defaults: { value: 0, maximum: 100 },
    ...look({
      name: "root",
      style: { height: frame.height, width: "fill", minWidth: 128, paddingX: rail.x },
      parts: [
        {
          name: "area",
          style: { grow: 1 },
          parts: [
            { name: "track", only: ["!disabled"], style: { ...track, left: 0, right: 0, background: facts.paint("slider", "track", "$controlTrack") } },
            { name: "before", only: ["disabled"], style: { ...track, left: 0, width: { times: "value", percent: 100, plus: -gap }, background: "$controlTrack" } },
            { name: "after", only: ["disabled"], style: { ...track, right: 0, left: { times: "value", percent: 100, plus: gap }, background: "$controlTrack" } },
            { name: "fill", only: ["!disabled"], style: { ...track, left: 0, width: share, background: facts.paint("slider", "fill", "$accent") } },
            halo(2 * reach, { top: middle - reach, left: share, marginStart: -reach }),
            {
              name: "thumb",
              style: { position: "absolute", left: share, ...knob(rest), background: facts.paint("slider", "thumb", "$accent") },
              when: [rule(["disabled"], { ...knob(off), background: "#00000000", border: 2, borderColor: "$control" }), rule(["pressed"], knob(pressed))],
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
  const part = (name, only, width, background) => ({ name, only, style: { position: "absolute", left: 0, top: 0, height: line.length, borderRadius: line.length / 2, width, background } });
  return {
    defaults: { maximum: 100 },
    ...look(
      {
        name: "box",
        style: { alignItems: "center", height, width: "fill" },
        parts: [
          {
            name: "track",
            style: { height: line.length, grow: 1, borderRadius: line.length / 2, background: "$controlTrack", overflow: "hidden" },
            when: [rule(["indeterminate"], { height: thin, borderRadius: 0, background: "$accentFaint" })],
            parts: [part("secondary", ["has:secondary"], { times: "secondary", percent: 1 }, "$accentFaint"), part("fill", ["has:value", "!indeterminate"], share, facts.paint("progress-bar", "fill", "$accent"))],
          },
        ],
      },
      [{ if: ["indeterminate"], what: "The moving indicator of an unknown progress is motion" }],
    ),
  };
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
        { name: "filled", only: ["has:value"], style: { position: "absolute", left: 0, top: 0, bottom: 0, overflow: "hidden", ...filled(sizes[0]) }, when: inSizes(filled), parts: [star("full", facts.paint("rating-bar", "full", "$accent"), "$accentFaint")] },
      ],
    }),
  };
}
