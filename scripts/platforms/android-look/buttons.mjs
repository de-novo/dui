// Buttons: a box a little smaller than the view, with a label in capitals.
import { INSET } from "./probes.mjs";
import { centred, HIGHLIGHTS, highlights, look, rule, text } from "./shared.mjs";

const inset = { position: "absolute", left: INSET.x, right: INSET.x, top: INSET.y, bottom: INSET.y };

const raised = (facts, id) => [
  rule(["pressed"], { elevation: facts.elevation(`${id}-pressed`) }),
  rule(["disabled"], { elevation: facts.elevation(`${id}-disabled`), background: facts.paint(`${id}-disabled`, "fill", "$buttonDisabled") }),
];

const inVariant = (variant, rules) => rules.map(({ if: conditions, style }) => rule([`variant:${variant}`, ...conditions], style));

const face = (facts, id, more = []) => ({
  name: "face",
  style: { ...inset, borderRadius: facts.corner(`${id}-disabled`), background: facts.paint(id, "fill", "$button"), elevation: facts.elevation(id) },
  when: [...raised(facts, id), ...more],
});

/// The highlight lies over the box and under the label.
const highlight = (facts, id) => {
  for (const [state, color] of Object.entries(HIGHLIGHTS)) facts.paint(`${id}-${state}`, "fill", `${color} over $button`);
  return { name: "highlight", style: { ...inset, borderRadius: facts.corner(`${id}-disabled`) }, when: highlights() };
};

function boxOf(facts, id) {
  const [frame, label] = [facts.size(id), facts.label(id).frame];
  return { ...centred, minHeight: frame.height, minWidth: frame.width, paddingX: label.x };
}

export function button(facts) {
  const bare = (variant) => inVariant(variant, [rule([], { background: facts.paint(`button.${variant}`, "fill", "#00000000"), elevation: facts.elevation(`button.${variant}`) })]);
  const small = facts.label("button-small").frame.x;
  return look({
    name: "button",
    type: "button",
    style: { ...boxOf(facts, "button"), gap: 8, color: facts.textColor("button", "$textPrimary") },
    when: [
      rule(["size:small"], { minWidth: 48, paddingX: small }),
      rule(["variant:colored"], { color: facts.textColor("button.colored", "$inverse") }),
      rule(["variant:colored", "disabled"], { color: facts.textColor("button.colored-disabled", "$inverseFaint") }),
      rule(["variant:borderless-colored"], { color: facts.textColor("button.borderless-colored", "$accent") }),
      rule(["variant:borderless-colored", "disabled"], { color: facts.textColor("button.borderless-colored-disabled", "$controlDisabled") }),
    ],
    parts: [
      face(facts, "button", [rule(["variant:colored", "!disabled"], { background: facts.paint("button.colored", "fill", "$accent") }), ...bare("borderless"), ...bare("borderless-colored")]),
      highlight(facts, "button"),
      { name: "icon", style: { square: 24 }, slot: "icon" },
      text("label", undefined, { textAlign: "center" }),
      text("content", undefined, { textAlign: "center" }),
    ],
  });
}

export function iconButton(facts) {
  const { width, height } = facts.size("icon-button");
  const [x, y] = [(width - 24) / 2, (height - 24) / 2];
  return look({
    name: "button",
    style: { ...centred, padding: [y, x, y, x], color: "$textPrimary" },
    parts: [face(facts, "icon-button"), highlight(facts, "icon-button"), { name: "icon", style: { square: 24 }, slot: "icon" }, text("content")],
  });
}

export function toggleButton(facts) {
  const line = facts.run("toggle-button", "column", "$control");
  const bottom = facts.size("toggle-button").height - line.start - line.length;
  const state = (name, condition, words) => ({ name, only: [condition, "!slot:label|content"], text: words });
  return look({
    name: "button",
    type: "button",
    style: { ...boxOf(facts, "button"), color: facts.textColor("toggle-button", "$textPrimary") },
    parts: [
      face(facts, "toggle-button"),
      highlight(facts, "toggle-button"),
      {
        name: "line",
        style: { position: "absolute", left: INSET.x, right: INSET.x, bottom, height: line.length, background: facts.paint("toggle-button", "line", "$control") },
        when: [
          rule(["checked"], { background: facts.paint("toggle-button-checked", "line", "$accent") }),
          rule(["disabled"], { background: "$controlDisabled" }),
        ],
      },
      { ...text("label"), only: ["slot:label"] },
      text("content"),
      state("on", "checked", "ON"),
      state("off", "!checked", "OFF"),
    ],
  });
}
