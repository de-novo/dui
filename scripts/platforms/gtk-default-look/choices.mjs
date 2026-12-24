// What is on or off in GTK's own theme, and the group that holds one choice of several.
import { stateSigns } from "../gtk-look/choices.mjs";
import { DISABLED, icon, look, text } from "../gtk-look/shared.mjs";
import { EDGE, NONE, SHADOW, box, disabled, innerRing, ring } from "./boxes.mjs";
import { states } from "./buttons.mjs";

/// The knob of a switch covers its whole height, edge included.
export function toggle(facts) {
  const [track, off, on] = [facts.size("switch"), facts.node("switch", "slider"), facts.node("switch-checked", "slider")];
  const radius = track.height / 2;
  const groove = (id, edge, fill) => {
    facts.paint(id, "column.fill.1", fill);
    return { background: fill, borderColor: edge };
  };
  const knob = (id, edge, fill) => box(facts, id, { edge, fill, at: "knobColumn", round: true });
  facts.paint("switch-focused", "ringOutside", "$ring");
  return look({
    name: "track",
    style: { ...track, border: EDGE, borderRadius: radius, ...groove("switch", "$line", "$trough") },
    when: [
      { if: ["checked"], style: groove("switch-checked", "$accentLine", "$accent") },
      { if: ["disabled"], style: groove("switch-disabled", "$line", "$dim") },
    ],
    parts: [
      ...stateSigns(facts, { edge: EDGE, faint: { color: facts.ink("switch-shapes-disabled", "image", "$dimText"), opacity: DISABLED } }),
      {
        name: "knob",
        style: { position: "absolute", left: off.x - EDGE, top: off.y - EDGE, square: off.width, border: EDGE, borderRadius: radius, ...knob("switch", "$line", "$raised") },
        when: [
          { if: ["hovered"], style: knob("switch-hovered", "$line", "$moved") },
          { if: ["pressed"], style: knob("switch-pressed", "$line", "$moved") },
          { if: ["checked"], style: { left: on.x - EDGE, borderColor: "$accentLine" } },
          { if: ["disabled"], style: knob("switch-disabled", "$dimLine", "$dim") },
        ],
      },
      // The ring lies around the track.
      ring("$ring", radius + 2, ["focused"], { inset: -EDGE - 2 }),
    ],
  });
}

const CHECK_SHADOW = "0px 1px 0px 0px #0000000c";
const PRESSED = `inset 0px 1px 0px 0px $pressShade`;

/// The box of a check button or a radio button. It looks the same in a window that is not
/// active.
function choiceBox(facts, kind, node, parts) {
  const { width } = facts.node(kind, node);
  const on = kind === "checkbox" ? [["checked"], ["mixed"]] : [["checked"]];
  const fill = (id, edge, name, below = CHECK_SHADOW) => {
    // The first point of a round box mixes with its edge.
    if (below === PRESSED && kind === "checkbox") facts.paint(id, "edge", `$pressShade over $${name}`);
    // The mark covers the middle, and the corners of a radio button its ends.
    return { ...box(facts, id, { edge, fill: `$${name}`, below: below === PRESSED ? NONE : below, round: true }), boxShadow: below };
  };
  return {
    name: "box",
    style: { alignItems: "center", justifyContent: "center", square: width, border: EDGE, borderRadius: kind === "checkbox" ? facts.radius(kind) : width / 2, ...fill(kind, "$checkLine", "check"), color: "$onAccent" },
    when: [
      { if: ["hovered"], style: fill(`${kind}-hovered`, "$checkLine", "checkMoved") },
      { if: ["pressed"], style: fill(`${kind}-pressed`, "$checkLine", "checkPressed", PRESSED) },
      ...on.flatMap((state) => [
        { if: state, style: fill(`${kind}-checked`, "$checkedLine", "checked") },
        { if: [...state, "hovered"], style: fill(`${kind}-checked-hovered`, "$checkedLine", "checkedMoved") },
        { if: [...state, "pressed"], style: fill(`${kind}-checked-pressed`, "$checkedLine", "checkedPressed", PRESSED) },
      ]),
      { if: ["disabled"], style: { boxShadow: NONE, color: "$onAccent/0.7" } },
    ],
    parts,
  };
}

function choice(facts, kind, node, parts) {
  const [frame, mark, label] = [facts.size(kind), facts.node(kind, node), facts.node(kind, "label")];
  facts.ink(`${kind}-disabled`, "label", "$dimText");
  return look({
    name: "root",
    type: "body",
    style: { alignItems: "center", minHeight: frame.height, paddingX: mark.x, gap: label.x - mark.x - mark.width, color: facts.ink(kind, "label", "$text") },
    when: [{ if: ["focused"], style: { ...innerRing(facts, `${kind}-focused`), borderRadius: facts.radius(`${kind}-focused`, "ringRadius") } }, disabled],
    parts: [choiceBox(facts, kind, node, parts), text("label"), text("content")],
  });
}

export function checkbox(facts) {
  const { width } = facts.node("checkbox", "check");
  const over = { position: "absolute", left: -EDGE, top: -EDGE, square: width };
  return choice(facts, "checkbox", "check", [
    { name: "mark", only: ["checked", "!mixed"], style: over, glyph: "check" },
    { name: "dash", only: ["mixed"], style: over, glyph: "dash" },
  ]);
}

export function radio(facts) {
  // A round dot as large as the ink in the picture.
  const size = Math.round(2 * Math.sqrt(facts.probe("radio-button-checked", "mark").area / Math.PI));
  return choice(facts, "radio-button", "radio", [{ name: "dot", only: ["checked"], style: { square: size, borderRadius: size / 2, background: "$onAccent" }, when: [{ if: ["disabled"], style: { background: "$onAccent/0.7" } }] }]);
}

/// The buttons of a stack switcher share the edge between them, and each has the same width with
/// the edge at its left; the last one has one at its right as well.
export function segments(facts) {
  const first = facts.node("segmented-control", "button");
  const line = (state, color) => ({ if: state, style: { borderLeftColor: color } });
  facts.paint("segmented-control", "joints.0", "$line");
  return look(
    {
      name: "group",
      style: { height: first.height, border: EDGE, borderColor: "$line", borderRadius: facts.radius("segmented-control"), overflow: "hidden", boxShadow: SHADOW, color: "$text" },
      when: [
        { if: ["inactive"], style: { borderColor: "$dimLine", boxShadow: NONE } },
        { if: ["disabled"], style: { borderColor: facts.paint("segmented-control-disabled", "joints.0", "$dimLine") } },
      ],
      parts: [
        {
          name: "item",
          style: { grow: 1, shrink: 1, flexBasis: 0, direction: "column", borderLeftWidth: EDGE, borderLeftStyle: "solid", borderLeftColor: "$line" },
          when: [line(["inactive"], "$dimLine"), line(["disabled"], "$dimLine"), { if: ["first"], style: { marginStart: -EDGE, borderLeftColor: "#00000000" } }],
          repeat: "slot:content",
          slot: "item",
          stretch: true,
        },
      ],
    },
    ["The line below the selected button, which GTK leaves out"],
  );
}

/// One button of a stack switcher: the fill of a button by its state, inside the group's edge.
export function segment(facts) {
  const id = "segmented-control-attention";
  const [frame, around] = [facts.node(id, "button"), facts.node(id, "label", 1)];
  const [word, dot] = [facts.label(id, 1).frame, facts.probe(id, "dot")];
  const size = Math.round(dot.width);
  const inside = (style) => Object.fromEntries(Object.entries(style).filter(([name]) => name !== "borderColor" && name !== "boxShadow"));
  const selected = (conditions) => conditions.map((one) => (one === "checked" ? "selected" : one));
  const label = (name) => ({ name, style: { whiteSpace: "nowrap" }, slot: name });
  return look({
    name: "segment",
    type: "body",
    style: { alignItems: "center", justifyContent: "center", height: frame.height - 2 * EDGE, ...inside(box(facts, "button", { edge: "$line", fill: "$raised" })), color: "$text" },
    // The line around the group and the one between two buttons belong to the group.
    when: [...states(facts).map((rule) => ({ if: selected(rule.if), style: inside(rule.style) })), { if: ["slot:label"], style: { minWidth: facts.node("segmented-control", "button").width - 2 * EDGE } }],
    parts: [
      {
        name: "words",
        style: { alignItems: "center", height: around.height, paddingX: word.x - around.x, gap: 6 },
        parts: [
          icon("icon"),
          label("label"),
          label("content"),
          { name: "attention", only: ["has:attention", "!is:attention=0"], style: { position: "absolute", right: 0, top: dot.y - around.y, square: size, borderRadius: size / 2, background: "$attention" } },
        ],
      },
    ],
  });
}
