// Buttons: a filled box whose color is a share of the text color, with a bold label.
import { DISABLED, FLAT_DISABLED, icon, look, mark, ringInside, ringOutside, selectedText, text } from "./shared.mjs";

/// The colors of a button of one kind of case (`button`, `toggle-button`, …) by state.
function fills(facts, base, token = "text") {
  return [
    { if: ["hovered"], style: { background: facts.share(`${base}-hovered`, "fill", token) } },
    { if: ["pressed"], style: { background: facts.share(`${base}-pressed`, "fill", token) } },
  ];
}

const inVariant = (variant, rules) => rules.map((rule) => ({ ...rule, if: [`variant:${variant}`, ...rule.if] }));

/// The box every button has; the case gives its size and the padding at its sides.
export function boxOf(facts, id) {
  const [frame, first] = [facts.size(id), facts.label(id)];
  return {
    alignItems: "center",
    justifyContent: "center",
    height: frame.height,
    paddingX: first ? first.frame.x : 0,
    borderRadius: facts.radius(id),
    background: facts.share(id, "fill"),
    color: facts.ink("button", "label", "$text"),
  };
}

export const disabled = { if: ["disabled"], style: { opacity: DISABLED } };
export const focused = (facts) => ({ if: ["focused"], style: ringInside(facts.paint("button-flat-focused", "ring", "$accentText/0.5")) });

/// A suggested button: the accent color, lighter under the pointer and darker when pressed.
function suggested(facts) {
  const paint = (state, color) => ({ background: facts.paint(`button-suggested${state}`, "fill", color) });
  return inVariant("suggested", [
    { if: [], style: { ...paint("", "$accent"), color: facts.ink("button-suggested", "label", "$onAccent") } },
    { if: ["hovered"], style: paint("-hovered", "#ffffff/0.1 over $accent") },
    { if: ["pressed"], style: paint("-pressed", "#000000/0.2 over $accent") },
    { if: ["focused"], style: { boxShadow: "none" } },
  ]);
}

const destructive = (facts) =>
  inVariant("destructive", [
    { if: [], style: { background: facts.share("button-destructive", "fill", "errorText"), color: facts.ink("button-destructive", "label", "$errorText") } },
    ...fills(facts, "button-destructive", "errorText"),
    { if: ["focused"], style: ringInside("$errorText/0.5") },
  ]);

/// A control without a box when disabled; the picture shows the opacity in its text or icon.
const flatDisabled = (facts, id) => ({ if: ["disabled"], style: { opacity: facts.dims(`${id}-disabled`, "$text", FLAT_DISABLED) } });

const flat = (facts) => inVariant("flat", [{ if: [], style: { background: facts.paint("button-flat", "fill", "#00000000") } }, ...fills(facts, "button-flat"), flatDisabled(facts, "button-flat")]);

const checked = (facts) => [
  { if: ["checked"], style: { background: facts.share("toggle-button-checked", "fill") } },
  { if: ["checked", "hovered"], style: { background: facts.share("toggle-button-checked-hovered", "fill") } },
  { if: ["checked", "pressed"], style: { background: facts.share("toggle-button-checked-pressed", "fill") } },
];

/// A button with an icon alone is as wide as it is high.
const iconOnly = (facts) => ({ if: ["slot:icon", "!slot:label|content"], style: { paddingX: 0, width: facts.size("icon-button").width } });

export function button(facts, id = "button") {
  const radius = facts.radius("button");
  return look({
    name: "button",
    type: "bold",
    style: { ...boxOf(facts, id), gap: 6 },
    when: [...fills(facts, "button"), ...checked(facts), focused(facts), ...suggested(facts), ...destructive(facts), disabled, ...flat(facts), iconOnly(facts)],
    parts: [
      icon("icon"),
      text("label"),
      text("content"),
      ringOutside(facts.paint("button-suggested-focused", "ringOutside", "$accentText/0.5"), radius, ["focused", "variant:suggested"]),
    ],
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
  const [entry, button] = [facts.node("drop-down-list-combo-entry", "entry"), facts.node("drop-down-list-combo-entry", "button")];
  // The two boxes share one point, which is as dark as both together.
  const joint = { name: "joint", only: ["has:entry", "!has:editor"], style: { position: "absolute", top: 0, bottom: 0, left: button.x, width: entry.width - button.x, background: facts.share("text-field", "fill") } };
  const [label, arrow] = [facts.label("drop-down-list").frame, facts.node("drop-down-list", "arrow")];
  return look({
    name: "button",
    type: "bold",
    style: { ...boxOf(facts, "drop-down-list"), justifyContent: "spaceBetween", gap: arrow.x - label.x - label.width },
    when: [...fills(facts, "drop-down-list"), focused(facts), disabled, ...comboBox(facts), { if: EDITOR, style: { ...inPlace(facts), background: "#00000000", boxShadow: "none" } }],
    parts: [joint, ...editor(facts), cellIcon, { ...text("text"), only: [NOT_EDITOR], when: [namedCell] }, selectedText(EDITOR), text("content"), text("placeholder"), { ...mark("arrow", "down"), when: [aboveBox] }],
  });
}

/// The entry with a button in place of a cell that the user edits (`editor`). The entry has
/// square corners. `edge` is that of the box.
export const EDITOR = ["has:entry", "has:editor"];
export const NOT_EDITOR = "!has:entry or !has:editor";
export const aboveBox = { if: EDITOR, style: { position: "relative" } };
export function inPlace(facts, edge = 0) {
  const [entry, word] = ["entry", "text"].map((name) => facts.node("tree-edited-combo-entry", name));
  return { paddingStart: word.x - entry.x - edge };
}
export function besideEntry(facts, edge = 0) {
  const { width } = facts.node("tree-edited-combo-entry", "button");
  const corner = facts.radius("drop-down-list");
  return { position: "absolute", top: -edge, bottom: -edge, right: -edge, width, borderTopRightRadius: corner, borderBottomRightRadius: corner };
}

/// The two boxes of the editor. They share one point, over which the ring of the entry goes.
function editor(facts) {
  const [box, entry] = ["combobox", "entry"].map((name) => facts.node("tree-edited-combo-entry", name));
  const right = box.x + box.width - entry.x - entry.width;
  return [
    { name: "side", only: EDITOR, style: { ...besideEntry(facts), background: facts.share("drop-down-list", "fill") } },
    { name: "entry", only: EDITOR, style: { position: "absolute", top: 0, bottom: 0, left: 0, right, background: "$view", ...ringInside("$accentText/0.5") } },
  ];
}

/// A combo box shows its row in a cell, which has its own padding. One with an entry is an entry
/// and a button side by side, and the text looks like that of the entry.
const CELL = 2;
/// The icon of an application stands in a cell without padding, right before the name.
export const cellIcon = { name: "icon", only: ["slot:icon"], style: { square: 16 }, slot: "icon" };
export const namedCell = { if: ["slot:icon"], style: { marginStart: CELL, grow: 1 } };
export function comboBox(facts, edge = 0) {
  const [cell, word] = [facts.node("drop-down-list-combo", "cellview"), facts.node("drop-down-list-combo-entry", "text")];
  return [
    { if: ["has:cell"], style: { paddingStart: cell.x + CELL - edge } },
    { if: ["has:editor"], style: { width: "fill" } },
    { if: ["has:entry"], type: "body", style: { paddingStart: word.x - edge } },
    { if: ["slot:icon"], style: { paddingStart: cell.x - edge, gap: 0 } },
  ];
}

export function colorButton(facts) {
  const [frame, inner] = [facts.size("color-button"), facts.case("color-button").parts.nodes[1].content];
  return look(
    {
      name: "button",
      style: { ...boxOf(facts, "color-button"), width: frame.width },
      when: [...fills(facts, "button"), focused(facts), disabled],
      parts: [
        {
          name: "swatch",
          style: { width: inner.width, height: inner.height, borderRadius: facts.radius("color-button", "swatchRadius"), background: { author: "accentColor", else: facts.probe("color-button", "swatch") } },
        },
      ],
    },
    ["The chosen color unless the app gives one as its accent color"],
  );
}

export function volumeButton(facts) {
  const { width } = facts.size("volume-button");
  return look(
    {
      name: "button",
      style: { alignItems: "center", justifyContent: "center", square: width, borderRadius: facts.radius("volume-button-hovered"), color: "$text" },
      when: [...fills(facts, "button-flat"), focused(facts), flatDisabled(facts, "volume-button")],
      parts: [
        { ...icon("icon"), only: ["slot:icon"] },
        { ...mark("speaker", "volume"), only: ["!slot:icon"] },
      ],
    },
    [{ if: ["!slot:icon"], what: "The outline of the symbolic icon; an equivalent simple shape is drawn" }],
  );
}

export function link(facts) {
  const label = (name) => ({ name, style: { whiteSpace: "nowrap", textDecorationLine: "underline" }, slot: name });
  return look({
    name: "link",
    type: "body",
    style: { alignItems: "center", justifyContent: "center", minHeight: facts.size("link").height, paddingX: facts.label("link").frame.x, borderRadius: facts.radius("button"), color: facts.ink("link", "label", "$accentText") },
    when: [
      { if: ["is:visited=1"], style: { color: facts.ink("link-visited", "label", "$visited") } },
      { if: ["hovered"], style: { color: facts.ink("link-hovered", "label", "$accentTextHovered") } },
      { if: ["disabled"], style: { color: facts.ink("link-disabled", "label", "$text/0.5"), opacity: facts.dims("link-disabled", "$text/0.5", FLAT_DISABLED) } },
      focused(facts),
    ],
    parts: [label("label"), label("content")],
  });
}
