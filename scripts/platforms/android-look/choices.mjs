// Marks that are on or off, each with its label.
import { nodeOf } from "./probes.mjs";
import { centred, halo, look, rule, text } from "./shared.mjs";

/// The highlight of a mark that is on has its color.
const lit = (focused) => [rule(["checked", "hovered"], { background: "$accent/0.04" }), rule(["checked", "focused"], { background: focused }), rule(["checked", "pressed"], { background: "$accent/0.16" })];

/// The label in black or white that a view of this kind draws beside its mark.
function row(facts, id, parts, more = {}) {
  const frame = facts.size(id);
  return look({
    name: "root",
    style: { alignItems: "center", minHeight: frame.height, color: facts.textColor(id, "$label"), ...more },
    when: [rule(["disabled"], { color: facts.textColor(`${id}-disabled`, "$disabled") })],
    parts,
  });
}

/// The mark in the middle of its target, with the highlight that reaches over it.
function target(facts, id, name, mark) {
  const { width } = facts.drawable(id, name, "button");
  const radius = 18;
  const at = { left: width / 2 - radius, top: width / 2 - radius };
  facts.paint(`${id}-focused`, "halo", "$highlight");
  return {
    name: "target",
    style: { ...centred, square: width, color: "$control" },
    when: [rule(["checked"], { color: "$accent" }), rule(["disabled"], { color: "$controlDisabled" })],
    parts: [halo(2 * radius, at, lit(facts.paint(`${id}-checked-focused`, "halo", "$accent/0.12"))), mark],
  };
}

export function checkbox(facts) {
  const whole = facts.run("checkbox", "column", "$control");
  const [edge] = whole.parts;
  const radius = 2;
  const { name } = nodeOf(facts.case("checkbox"), "CheckBox");
  return row(facts, "checkbox", [
    target(facts, "checkbox", name, {
      name: "box",
      style: { ...centred, square: whole.length, borderRadius: radius },
      parts: [
        { name: "ring", only: ["!checked"], style: { position: "absolute", inset: 0, borderRadius: radius, border: edge[1], borderColor: "$control" }, when: [rule(["disabled"], { borderColor: "$controlDisabled" })] },
        { name: "fill", only: ["checked"], style: { position: "absolute", inset: 0 }, glyph: "checkedBox" },
      ],
    }),
    text("label", "body1"),
    text("content", "body1"),
  ]);
}

export function radioButton(facts) {
  const ring = facts.run("radio-button", "column", "$control");
  const checked = facts.run("radio-button-checked", "column", "$accent").parts;
  const dot = Math.round(checked.slice(1, -1).reduce((sum, [, length]) => sum + length, 0));
  const paint = (name) => [rule(["checked"], { [name]: "$accent" }), rule(["disabled"], { [name]: "$controlDisabled" })];
  return row(facts, "radio-button", [
    target(facts, "radio-button", "RadioButton", {
      name: "ring",
      style: { ...centred, square: ring.length, borderRadius: ring.length / 2, border: ring.parts[0][1], borderColor: "$control" },
      when: paint("borderColor"),
      parts: [{ name: "dot", only: ["checked"], style: { square: dot + 1, borderRadius: (dot + 1) / 2, background: "$accent" }, when: [rule(["disabled"], { background: "$controlDisabled" })] }],
    }),
    text("label", "body1"),
    text("content", "body1"),
  ]);
}

export function toggle(facts) {
  const [bare, track] = [facts.size("switch-bare"), facts.drawable("switch-bare", "Switch", "track")];
  const [off, on] = ["switch-bare", "switch-bare-checked"].map((id) => facts.drawable(id, "Switch", "thumb"));
  const [size, radius] = [20, 18];
  const inside = (off.width - size) / 2;
  const travel = on.x - off.x;
  const label = facts.label("switch").frame;
  const gap = facts.drawable("switch", "Switch", "thumb").x - label.x - label.width;
  const words = (name) => ({ ...text(name, "body1", { grow: 1, paddingEnd: gap }) });
  return row(
    facts,
    "switch",
    [
      words("label"),
      words("content"),
      {
        name: "box",
        style: { width: bare.width, height: bare.height },
        parts: [
          halo(2 * radius, { left: off.width / 2 - radius, top: off.height / 2 - radius }, [rule(["checked"], { left: off.width / 2 - radius + travel }), ...lit("$accent/0.12")]),
          {
            name: "track",
            style: { position: "absolute", left: track.x - 4.5, width: 34, top: 6.5, height: 14, borderRadius: 7, background: "$switchTrack" },
            when: [rule(["checked"], { background: "$accentFaint" }), rule(["disabled"], { background: "$foreground/0.07" })],
          },
          {
            name: "thumb",
            style: { position: "absolute", left: inside, top: inside, square: size, borderRadius: size / 2, background: "$thumb", boxShadow: "0px 1px 3px 0px #00000066" },
            when: [rule(["checked"], { left: inside + travel, background: "$accent" }), rule(["disabled"], { background: "$thumbDisabled" })],
          },
        ],
      },
    ],
    { gap: 0 },
  );
}
