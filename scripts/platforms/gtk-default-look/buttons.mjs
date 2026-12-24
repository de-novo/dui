// The buttons of GTK's own theme.
import { EDITOR, NOT_EDITOR, aboveBox, besideEntry, cellIcon, comboBox, inPlace, namedCell } from "../gtk-look/buttons.mjs";
import { DISABLED, icon, look, mark, selectedText, text } from "../gtk-look/shared.mjs";
import { EDGE, NONE, box, flat, innerRing, ring } from "./boxes.mjs";

/// An icon in a control that is disabled is half as strong as the text beside it.
const faint = { if: ["disabled"], style: { opacity: DISABLED } };
const inVariant = (variant, rules) => rules.map((rule) => ({ ...rule, if: [`variant:${variant}`, ...rule.if] }));

/// The states of a plain button. In a window that is not active only the edge is left, and
/// what is held or on keeps a fill.
export function states(facts) {
  const inactive = { edge: "$dimLine", below: NONE, inactive: true };
  const rule = (conditions, id, parts, color) => ({ if: conditions, style: { ...box(facts, id, parts), ...(color ? { color: facts.ink(id, "label", color, 0, parts.inactive) } : {}) } });
  return [
    rule(["hovered"], "button-hovered", { edge: "$line", fill: "$moved" }),
    rule(["pressed"], "button-pressed", { edge: "$line", fill: "$pressed", below: NONE }),
    rule(["checked"], "toggle-button-checked", { edge: "$line", fill: "$on", below: NONE }),
    rule(["checked", "hovered"], "toggle-button-checked-hovered", { edge: "$line", fill: "$onMoved", below: NONE }),
    rule(["checked", "pressed"], "toggle-button-checked-pressed", { edge: "$line", fill: "$onPressed", below: NONE }),
    rule(["inactive"], "button", { ...inactive, fill: "$window" }, "$dimText"),
    rule(["inactive", "pressed"], "button-pressed", { ...inactive, fill: "$onInactive" }),
    rule(["inactive", "checked"], "toggle-button-checked", { ...inactive, fill: "$onInactive" }),
    rule(["disabled"], "button-disabled", { edge: "$dimLine", fill: "$dim" }, "$dimText"),
    rule(["disabled", "checked"], "toggle-button-checked-disabled", { edge: "$dimLine", fill: "$onDim", below: NONE }),
    rule(["disabled", "inactive"], "button-disabled", { ...inactive, fill: "$dim" }, "$inactiveDimText"),
    rule(["disabled", "inactive", "checked"], "toggle-button-checked-disabled", { ...inactive, fill: "$onInactive" }),
  ];
}

/// A button filled with a color of its own; it looks the same in a window that is not active.
function colored(facts, name) {
  const id = `button-${name}`;
  const ink = { color: facts.ink(id, "label", "$onAccent") };
  const held = { edge: `$${name}MovedLine`, fill: `$${name}Pressed`, below: NONE };
  return inVariant(name, [
    { if: ["!disabled"], style: { ...box(facts, id, { edge: `$${name}Line`, fill: `$${name}` }), ...ink } },
    { if: ["hovered"], style: { ...box(facts, `${id}-hovered`, { edge: `$${name}MovedLine`, fill: `$${name}Moved` }), ...ink } },
    { if: ["pressed"], style: { ...box(facts, `${id}-pressed`, held), ...ink } },
    { if: ["disabled", "inactive"], style: { color: facts.ink(`${id}-disabled`, "label", "$dimText", 0, true) } },
  ]);
}

/// A button without a box until the pointer is on it.
function bare(facts) {
  const none = { ...flat("#00000000"), borderColor: "#00000000", boxShadow: NONE };
  const filled = (state, color) => ({ ...none, background: facts.paint(`button-flat-${state}`, "fill", color) });
  return inVariant("flat", [
    { if: [], style: none },
    { if: ["hovered"], style: filled("hovered", "$flatMoved") },
    { if: ["pressed"], style: filled("pressed", "$flatPressed") },
    { if: ["inactive"], style: none },
    { if: ["inactive", "pressed"], style: box(facts, "button-flat-pressed", { edge: "$dimLine", fill: "$onInactive", below: NONE, inactive: true }) },
  ]);
}

/// The box of a button; the case gives its size and the padding at its sides.
export function boxOf(facts, id) {
  const [frame, first] = [facts.size(id), facts.label(id)];
  return {
    alignItems: "center",
    justifyContent: "center",
    height: frame.height,
    paddingX: first ? first.frame.x - EDGE : 0,
    border: EDGE,
    borderRadius: facts.radius(id),
    ...box(facts, id, { edge: "$line", fill: "$raised" }),
    color: "$text",
  };
}

const iconOnly = (facts) => ({ if: ["slot:icon", "!slot:label|content"], style: { paddingX: 0, width: facts.size("icon-button").width } });

function rings(facts) {
  const radius = facts.radius("button");
  const onColor = ["suggested", "destructive"];
  facts.paint("button-focused", "ring", "$ring over $raised");
  facts.paint("button-suggested-focused", "ring", "$ringOnColor over $suggested");
  facts.paint("button-destructive-focused", "ring", "$ringOnColor over $destructive");
  return [
    ring("$ring", radius, ["focused", `!variant:${onColor.join("|")}`]),
    { ...ring("$ringOnColor", radius, ["focused", `variant:${onColor.join("|")}`]), name: "ring-on-color" },
  ];
}

export function button(facts, id = "button") {
  return look({
    name: "button",
    type: "body",
    style: { ...boxOf(facts, id), gap: 6 },
    when: [...states(facts), ...colored(facts, "suggested"), ...colored(facts, "destructive"), ...bare(facts), iconOnly(facts)],
    parts: [{ ...icon("icon"), when: [faint] }, text("label"), text("content"), ...rings(facts)],
  });
}

export function menuButton(facts) {
  const base = button(facts, "menu-button");
  const [label, arrow] = [facts.label("menu-button").frame, facts.node("menu-button", "arrow")];
  base.root.style.gap = arrow.x - label.x - label.width;
  base.root.parts.splice(3, 0, { ...mark("arrow", "down"), only: ["!slot:icon"] });
  return base;
}

export function dropDown(facts) {
  const { width, height } = facts.node("drop-down-list-combo-entry", "entry");
  const corner = facts.radius("text-field");
  // The entry covers the left of the box; the line between them belongs to the button.
  const entry = {
    name: "entry",
    only: ["has:entry", "!has:editor"],
    style: { position: "absolute", left: -EDGE, top: -EDGE, width: width + EDGE, height, border: EDGE, borderColor: "$line", borderTopLeftRadius: corner, borderBottomLeftRadius: corner, background: "$view" },
    when: [{ if: ["disabled"], style: { background: "$dim" } }],
  };
  const [label, arrow] = [facts.label("drop-down-list").frame, facts.node("drop-down-list", "arrow")];
  return look({
    name: "button",
    type: "body",
    style: { ...boxOf(facts, "drop-down-list"), justifyContent: "spaceBetween", gap: arrow.x - label.x - label.width },
    when: [...states(facts), ...comboBox(facts, EDGE), { if: EDITOR, style: { ...flat("#00000000"), ...inPlace(facts, EDGE), borderColor: "#00000000", boxShadow: NONE } }],
    parts: [entry, ...editor(facts), cellIcon, { ...selectedText(EDITOR, true), when: [{ if: EDITOR, style: { color: "$viewText" } }] }, ...["text", "content", "placeholder"].map((name) => ({ ...text(name), ...(name === "text" ? { only: [NOT_EDITOR] } : {}), when: [...(name === "text" ? [namedCell] : []), { if: ["has:entry"], style: { position: "relative", color: "$viewText" } }, { if: ["has:entry", "disabled"], style: { color: "$dimText" } }] })), { ...mark("arrow", "down"), when: [aboveBox] }, { ...ring("$ring", facts.radius("button")), only: ["focused", NOT_EDITOR] }],
  });
}

/// The two boxes of a cell that the user edits. The edge of the entry has the accent color, and
/// the line between the two is the edge of the button.
function editor(facts) {
  const { width } = facts.node("tree-edited-combo-entry", "button");
  return [
    { name: "side", only: EDITOR, style: { ...besideEntry(facts, EDGE), border: EDGE, ...box(facts, "drop-down-list", { edge: "$line", fill: "$raised" }) }, when: states(facts) },
    { name: "entry", only: EDITOR, style: { position: "absolute", left: -EDGE, top: -EDGE, bottom: -EDGE, right: width - EDGE, border: EDGE, borderRightWidth: 0, borderColor: "$accent", background: "$view" }, parts: [ring("$ring", 0, [], { right: 0 })] },
  ];
}

export function colorButton(facts) {
  const id = "color-button";
  const [frame, inner] = [facts.size(id), facts.node(id, "colorswatch")];
  const swatch = { author: "accentColor", else: facts.probe(id, "swatch") };
  facts.paint(id, "swatchColumn.edge.0", `$swatchLine over ${facts.probe(id, "swatch")}`);
  return look(
    {
      name: "button",
      style: { ...boxOf(facts, id), paddingX: 0, width: frame.width },
      when: states(facts),
      parts: [
        {
          name: "swatch",
          style: { width: inner.width, height: inner.height, background: swatch, boxShadow: `inset 0px 0px 0px ${EDGE}px $swatchLine, 0px 1px 0px 0px $swatchLight` },
          when: [{ if: ["disabled"], style: { opacity: DISABLED, boxShadow: `inset 0px 0px 0px ${EDGE}px #00000099` } }],
        },
        ring("$ring", facts.radius("button")),
      ],
    },
    ["The chosen color unless the app gives one as its accent color"],
  );
}

export function volumeButton(facts) {
  const { width, height } = facts.size("volume-button");
  return look(
    {
      name: "button",
      style: { alignItems: "center", justifyContent: "center", width, height, borderRadius: facts.radius("volume-button-hovered"), color: "$text" },
      when: [
        { if: ["hovered"], style: { background: facts.paint("volume-button-hovered", "fill", "$flatMoved") } },
        { if: ["pressed"], style: { background: "$flatPressed" } },
        { if: ["inactive"], style: { background: "#00000000", color: facts.ink("volume-button", "image", "$dimText", 0, true) } },
        { if: ["disabled"], style: { color: facts.ink("volume-button-disabled", "image", "$dimText") } },
        { if: ["disabled", "inactive"], style: { color: facts.ink("volume-button-disabled", "image", "$inactiveDimText", 0, true) } },
        { if: ["focused"], style: innerRing(facts) },
      ],
      parts: [
        { ...icon("icon"), only: ["slot:icon"], when: [faint] },
        { ...mark("speaker", "volume"), only: ["!slot:icon"], when: [faint] },
      ],
    },
    [{ if: ["!slot:icon"], what: "The outline of the symbolic icon; an equivalent simple shape is drawn" }],
  );
}

export function link(facts) {
  const label = (name) => ({ name, style: { whiteSpace: "nowrap", textDecorationLine: "underline" }, slot: name });
  const ink = (id, color, inactive) => ({ color: facts.ink(id, "label", color, 0, inactive) });
  return look({
    name: "link",
    type: "body",
    style: { alignItems: "center", justifyContent: "center", minHeight: facts.size("link").height, paddingX: facts.label("link").frame.x, borderRadius: facts.radius("button"), ...ink("link", "$link") },
    when: [
      { if: ["inactive"], style: ink("link", "$dimText", true) },
      { if: ["pressed", "inactive"], style: { background: facts.paint("link-pressed", "fill", "$onInactive", { inactive: true }), boxShadow: `inset 0px 0px 0px ${EDGE}px $dimLine` } },
      { if: ["is:visited=1"], style: ink("link-visited", "$visited") },
      { if: ["hovered"], style: ink("link-hovered", "$linkMoved") },
      { if: ["disabled"], style: ink("link-disabled", "$linkDim") },
      { if: ["disabled", "inactive"], style: ink("link-disabled", "$inactiveDimText", true) },
      { if: ["focused"], style: innerRing(facts, "link-focused") },
    ],
    parts: [label("label"), label("content")],
  });
}

/// The button of a dialog is a button.
export function dialogAction(facts) {
  facts.shown("alert-dialog-info", { action: "$raised" });
  return button(facts);
}
