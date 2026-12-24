// Controls that are on or off, and the group that holds one choice of several.
import { DISABLED, KNOB_SHADOW, icon, look, mark, ringInside, ringOutside, text } from "./shared.mjs";
import { disabled } from "./buttons.mjs";

/// The sign beside the knob, for people who do not see the colors apart. `edge` is that of the
/// track, `faint` its style in a disabled switch where not the whole of it is dimmed.
export const stateSigns = (facts, { edge = 0, faint } = {}) => {
  const [on, off] = [1, 0].map((at) => facts.node("switch-shapes", "image", at)).sort((a, b) => a.x - b.x);
  const sign = (name, glyph, { x, y }, color, condition) => ({ ...mark(name, glyph, { position: "absolute", left: x - edge, top: y - edge, color }), only: ["has:shapes", condition], ...(faint ? { when: [{ if: ["disabled"], style: faint }] } : {}) });
  return [sign("on", "on", on, "$onAccent", "checked"), sign("off", "off", off, facts.ink("switch-shapes", "image", "$text"), "!checked")];
};

export function toggle(facts) {
  const [track, off, on] = [facts.size("switch"), facts.node("switch", "slider"), facts.node("switch-checked", "slider")];
  const radius = track.height / 2;
  const paint = (id, color) => ({ background: facts.paint(id, "track", color) });
  const share = (id) => ({ background: facts.share(id, "track") });
  return look({
    name: "track",
    style: { ...track, borderRadius: radius, ...share("switch") },
    when: [
      { if: ["hovered"], style: share("switch-hovered") },
      { if: ["pressed"], style: share("switch-pressed") },
      { if: ["checked"], style: paint("switch-checked", "$accent") },
      { if: ["checked", "hovered"], style: paint("switch-checked-hovered", "#ffffff/0.1 over $accent") },
      { if: ["checked", "pressed"], style: paint("switch-checked-pressed", "#000000/0.2 over $accent") },
      disabled,
    ],
    parts: [
      ...stateSigns(facts),
      {
        name: "knob",
        style: { position: "absolute", left: off.x, top: off.y, square: off.width, borderRadius: off.width / 2, background: facts.paint("switch", "knob", "$knob"), boxShadow: KNOB_SHADOW },
        when: [
          { if: ["hovered"], style: { background: facts.paint("switch-hovered", "knob", "#ffffff") } },
          { if: ["pressed"], style: { background: facts.paint("switch-pressed", "knob", "#ffffff") } },
          { if: ["checked"], style: { left: on.x, background: facts.paint("switch-checked", "knob", "#ffffff") } },
          { if: ["disabled"], style: { boxShadow: "none" } },
        ],
      },
      ringOutside(facts.paint("switch-focused", "ringOutside", "$accentText/0.5"), radius),
    ],
  });
}

/// The box of a check button or a radio button: an outline while off, the accent color on.
function choiceBox(facts, kind, node, parts) {
  const box = facts.node(kind, node);
  const edge = (state) => facts.share(`${kind}${state}`, "edge");
  const filled = (state, color) => {
    const seen = facts.paint(`${kind}${state}`, "fill", color);
    return { background: seen, borderColor: "#00000000" };
  };
  const on = kind === "checkbox" ? [["checked"], ["mixed"]] : [["checked"]];
  return {
    name: "box",
    style: { alignItems: "center", justifyContent: "center", square: box.width, borderRadius: facts.radius(kind), border: 2, borderColor: edge(""), color: "$onAccent" },
    when: [
      { if: ["hovered"], style: { borderColor: edge("-hovered") } },
      { if: ["pressed"], style: { background: facts.share(`${kind}-pressed`, "fill"), borderColor: "#00000000" } },
      ...on.flatMap((state) => [
        { if: state, style: filled("-checked", "$accent") },
        { if: [...state, "hovered"], style: filled("-checked-hovered", "#ffffff/0.1 over $accent") },
        { if: [...state, "pressed"], style: filled("-checked-pressed", "#000000/0.2 over $accent") },
      ]),
    ],
    parts,
  };
}

function choice(facts, kind, node, parts) {
  const [frame, box, label] = [facts.size(kind), facts.node(kind, node), facts.node(kind, "label")];
  return look({
    name: "root",
    type: "body",
    style: { alignItems: "center", minHeight: frame.height, paddingX: box.x, gap: label.x - box.x - box.width, color: facts.ink(kind, "label", "$text") },
    when: [{ if: ["focused"], style: { ...ringInside(facts.paint(`${kind}-focused`, "ring", "$accentText/0.5")), borderRadius: facts.radius(`${kind}-focused`, "ringRadius") } }, disabled],
    parts: [choiceBox(facts, kind, node, parts), text("label"), text("content")],
  });
}

export function checkbox(facts) {
  const { width } = facts.node("checkbox", "check");
  const over = { position: "absolute", left: -2, top: -2, square: width };
  return choice(facts, "checkbox", "check", [
    { name: "mark", only: ["checked", "!mixed"], style: over, glyph: "check" },
    { name: "dash", only: ["mixed"], style: over, glyph: "dash" },
  ]);
}

export function radio(facts) {
  const { width } = facts.probe("radio-button-checked", "mark");
  return choice(facts, "radio-button", "radio", [{ name: "dot", only: ["checked"], style: { square: width, borderRadius: width / 2, background: "$onAccent" } }]);
}

/// The joined buttons of a stack switcher overlap by the width of one point.
export function segments(facts) {
  const [first, second] = [facts.node("segmented-control", "button"), facts.node("segmented-control", "button", 1)];
  return look({
    name: "group",
    style: { height: first.height, borderRadius: facts.radius("segmented-control"), overflow: "hidden", color: "$text" },
    parts: [
      {
        name: "item",
        style: { grow: 1, shrink: 1, flexBasis: 0, direction: "column" },
        when: [{ if: ["!first"], style: { marginStart: second.x - first.width } }],
        repeat: "slot:content",
        slot: "item",
        stretch: true,
      },
    ],
  });
}

export function segment(facts) {
  const id = "segmented-control-attention";
  const [frame, around] = [facts.node(id, "button"), facts.node(id, "label", 1)];
  const [word, dot] = [facts.label(id, 1).frame, facts.probe(id, "dot")];
  // The dot ends where the box around the label does, at the height the words begin.
  // GTK puts that box on whole points, so a half of one that is left over in the middle comes after it.
  const size = 6;
  const label = (name) => ({ name, style: { whiteSpace: "nowrap" }, slot: name });
  return look({
    name: "segment",
    type: "bold",
    style: { alignItems: "center", justifyContent: "center", height: frame.height, paddingX: facts.case(id).parts.nodes.find(({ name }) => name === "button").content.x, background: facts.share("segmented-control", "fills.1"), color: "$text" },
    when: [
      { if: ["hovered"], style: { background: facts.share("segmented-control-second-hovered", "fills.1") } },
      { if: ["selected"], style: { background: facts.share("segmented-control", "fills.0") } },
      { if: ["disabled"], style: { opacity: DISABLED } },
      // A button with words is no narrower than those of the measured one, whose words are short.
      { if: ["slot:label"], style: { minWidth: facts.node("segmented-control", "button").width } },
    ],
    parts: [
      {
        name: "words",
        style: { alignItems: "center", height: around.height, paddingX: word.x - around.x, gap: 6 },
        parts: [
          icon("icon"),
          label("label"),
          label("content"),
          {
            name: "attention",
            only: ["has:attention", "!is:attention=0"],
            style: { position: "absolute", right: 0, top: dot.y - around.y, square: size, borderRadius: size / 2, background: "$accentText", pixelSnapping: "half-down" },
          },
        ],
      },
    ],
  });
}
