// Menus and popovers: the rows of a menu on a sheet of glass, and a popover with its arrow.
import { bubbleArrow, check, chevron, minus } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { DRAWN, placed } from "./marks.mjs";
import { castShadow, glassEdge } from "./paint.mjs";
import { text } from "./shared.mjs";

const CORNERS = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"];
const continuous = (radius) => ({ borderRadius: radius, ...Object.fromEntries(CORNERS.map((at) => [`corner${at}Shape`, "continuous"])) });
const CHOSEN = ["hovered", "!disabled"];
const COLUMN = "has:state-column";

const width = (facts, id) => facts.frame(id).width;
const label = (facts, id, at = 0) => facts.case(id).parts.labels[at];
const image = (facts, id, at = 0) => facts.case(id).parts.images[at].frame;
const token = ({ color }) => `$${color.replace(/Color$/, "")}`;

/// The room above the first row, which the fill of a highlighted row also keeps from both sides.
const inset = (facts) => facts.probe("menu-highlighted", "highlight").x;
const rowHeight = (facts) => label(facts, "menu", 1).frame.y - label(facts, "menu").frame.y;

export function menu(facts) {
  const color = (name, probe) => facts.color(name, "menu", probe);
  const shape = continuous(facts.case("menu").parts.corners[0].radius);
  return {
    source: "menu",
    hands: ["number:state-column", "number:submenu-column"],
    open: [{ what: "What shines through the glass from behind the window; it is drawn as over a plain window" }],
    root: {
      name: "menu",
      source: "measured",
      style: {
        position: "relative",
        direction: "column",
        paddingY: inset(facts),
        background: color("menuFill", "fill"),
        color: "$label",
        boxShadow: castShadow(facts, "menu"),
        ...shape,
      },
      parts: [
        // Behind the rows: a view of the app that reaches the edge covers the light.
        { name: "edge", source: "measured", style: { position: "absolute", inset: 0, ...shape, ...glassEdge(facts, "menu", "menu", "fill", "rim") } },
        { name: "items", style: { position: "relative", direction: "column" }, slot: "content" },
      ],
    },
  };
}

/// The colors of what stands in a row that is disabled or highlighted.
const inks = (facts) => [
  { if: ["disabled"], style: { color: "$tertiaryLabel" } },
  { if: CHOSEN, style: { color: facts.color("menuChosenInk", "menu-highlighted", "check", "color") } },
];

/// The mark of a state before the words. In a row with an icon it stands further from them.
function stateMark(facts, { name, state, draw, row }) {
  const box = facts.probe("menu-states", name);
  const style = placed(facts, `menu-${name}`, box, draw(box, "drawn"), { x: 0, y: inset(facts) + row * rowHeight(facts) });
  const aside = image(facts, "menu-states").x - image(facts, "menu-icon-state").x;
  return { name, source: "measured", only: [state, "!slot:state-icon"], glyph: `menu-${name}`, style, when: [{ if: ["slot:icon"], style: { left: style.left - aside } }, ...inks(facts)] };
}

/** An image of the application in place of these marks. */
function stateImage(facts) {
  const { x, y, width, height } = image(facts, "menu-state-image");
  return { name: "state-icon", source: "measured", only: ["slot:state-icon"], style: { position: "absolute", left: x, top: y - inset(facts), width, height }, slot: "state-icon" };
}

function submenuArrow(facts) {
  const box = facts.probe("menu-submenu", "arrow");
  const { left, ...style } = placed(facts, "menu-arrow", box, chevron(box, "right", "drawn"), { x: 0, y: inset(facts) });
  return { name: "arrow", source: "measured", only: ["has:submenu"], glyph: "menu-arrow", style: { ...style, right: width(facts, "menu-submenu") - left - style.width }, when: inks(facts) };
}

/// Where the parts of a row stand along it. AppKit makes a menu as wide as its widest row, so the
/// width of a menu tells how much room follows the words of that row.
function along(facts) {
  const start = label(facts, "menu").frame.x;
  const plain = (id, from) => width(facts, id) - from - start;
  const [copy, paste] = [plain("menu-icon-state", label(facts, "menu-icon-state").frame.x), plain("menu-separator", start)];
  const [character, command] = [1, 2].map((at) => label(facts, "menu-shortcut", at).frame);
  const keys = { signs: command.width, key: character.width, end: width(facts, "menu-shortcut") - character.x - character.width };
  const badge = facts.probe("menu-badge", "badge1");
  const badgeEnd = round(width(facts, "menu-badge") - badge.x - badge.width);
  const column = label(facts, "menu-states").frame.x;
  return {
    start,
    column,
    level: label(facts, "menu-level", 1).frame.x - start,
    submenu: start + width(facts, "menu-submenu") - width(facts, "menu"),
    keys: { ...keys, gap: width(facts, "menu-highlighted") - column - copy - keys.signs - keys.key - keys.end },
    badge: { end: badgeEnd, gap: round(width(facts, "menu-badge") - start - paste - badge.width - badgeEnd) },
  };
}

/// The words of a row, with a second line below them in a row that has one.
function words(facts) {
  const [, second] = label(facts, "menu-subtitle").runs;
  const lineHeight = label(facts, "menu-subtitle").frame.height - label(facts, "menu").frame.height;
  return {
    name: "words",
    only: ["slot:label"],
    style: { grow: 1, direction: "column" },
    parts: [
      text("label", "label"),
      { name: "subtitle", only: ["slot:subtitle"], style: { fontSize: second.font.pointSize, lineHeight, color: token(second) }, when: inks(facts), slot: "subtitle" },
    ],
  };
}

function badge(facts, place) {
  const box = facts.probe("menu-badge", "badge0");
  const { font } = label(facts, "menu-badge", 1).runs[0];
  // Of two badges the room beside the words is the same, whatever they say.
  const style = { marginStart: place.gap, height: box.height, borderRadius: box.height / 2, paddingX: 8, alignItems: "center", textWidthRounding: "none", fontSize: font.pointSize, fontWeight: font.weight, background: facts.color("menuBadge", "menu-badge", "badge0", "color") };
  return { name: "badge", source: "measured", only: ["slot:badge"], style, slot: "badge" };
}

// A menu gives each sign a whole number of points and one more, two around all of them and four
// after the key, whose own width it rounds up too.
const SIGNS = { around: 2, spacing: 1.13, afterKey: 4 };

/** The keys of a shortcut: the signs of the modifiers, which end where the column of the key begins. */
function shortcut(facts, { signs, key, gap }) {
  const color = token(label(facts, "menu-shortcut", 1));
  const part = (name, style) => ({ name, source: "measured", only: [`slot:${name}`], style: { ...style, color }, when: inks(facts), slot: name });
  return [
    part("shortcut-modifiers", { marginStart: gap, shrink: 0, minWidth: signs, paddingX: SIGNS.around, justifyContent: "end", letterSpacing: SIGNS.spacing, textWidthRounding: "none" }),
    part("shortcut", { shrink: 0, minWidth: key, paddingEnd: SIGNS.afterKey }),
  ];
}

export function menuItem(facts) {
  const at = along(facts);
  const height = rowHeight(facts);
  const header = label(facts, "menu-header");
  const icon = image(facts, "menu-icon");
  const side = inset(facts);
  const from = (plus) => ({ times: "indentation", by: at.level, plus });
  return {
    source: "menuItem",
    defaults: { indentation: 0 },
    open: [
      { if: ["checked"], ...DRAWN("The check mark") },
      { if: ["has:submenu"], ...DRAWN("The arrow") },
      { if: ["slot:state-icon"], what: "The size of the image, which moves the words; it is drawn as large as the check mark of AppKit" },
      { if: ["slot:shortcut"], what: "The font of the keys, which AppKit keeps for itself; the system font is drawn" },
      { if: ["slot:shortcut-modifiers"], what: "The column of the keys, which is as wide as the widest key of the menu; a row knows only its own" },
    ],
    root: {
      name: "item",
      source: "measured",
      style: { position: "relative", alignItems: "center", width: "fill", height, paddingStart: from(at.start), paddingEnd: at.start, whiteSpace: "nowrap", textWidthRounding: "whole" },
      when: [
        { if: [COLUMN], style: { paddingStart: from(at.column) } },
        { if: ["slot:subtitle"], style: { height: height + facts.frame("menu-subtitle").height - facts.frame("menu").height } },
        { if: ["slot:shortcut"], style: { paddingEnd: at.keys.end } },
        { if: ["slot:badge"], style: { paddingEnd: at.badge.end } },
        // The column of the arrows is as long as the menu.
        { if: ["has:submenu|submenu-column"], style: { paddingEnd: at.submenu } },
        { if: ["variant:section-header"], style: { fontSize: header.font.pointSize, fontWeight: header.font.weight, color: token(header), paddingTop: 2 * (header.frame.y - side) + header.frame.height - height } },
        { if: ["slot:content"], style: { height: "auto", paddingStart: 0, paddingEnd: 0 } },
        ...inks(facts),
      ],
      parts: [
        {
          name: "highlight",
          source: "measured",
          only: CHOSEN,
          style: { position: "absolute", left: side, right: side, top: 0, bottom: 0, background: facts.color("menuChosen", "menu-highlighted", "highlightFill"), borderRadius: facts.probe("menu-highlighted", "highlightCorner") },
        },
        stateMark(facts, { name: "check", state: "checked", draw: check, row: 0 }),
        stateMark(facts, { name: "mixed", state: "mixed", draw: minus, row: 1 }),
        stateImage(facts),
        { name: "icon", only: ["slot:icon"], style: { width: icon.width, height: icon.height, marginEnd: label(facts, "menu-icon").frame.x - icon.x - icon.width }, slot: "icon" },
        words(facts),
        { name: "content", only: ["slot:content"], style: { grow: 1, direction: "column" }, slot: "content" },
        ...shortcut(facts, at.keys),
        badge(facts, at.badge),
        submenuArrow(facts),
      ],
    },
  };
}

export function menuSeparator(facts) {
  const line = facts.probe("menu-separator", "line");
  const [above, below] = [0, 1].map((at) => label(facts, "menu-separator", at).frame.y);
  const top = line.y - inset(facts) - rowHeight(facts);
  return {
    source: "menuItem",
    root: {
      name: "room",
      source: "measured",
      style: { width: "fill", height: below - above - rowHeight(facts), paddingTop: top, paddingX: line.x },
      parts: [{ name: "line", source: "measured", style: { height: line.height, grow: 1, background: facts.color("menuLine", "menu-separator", "line", "color") } }],
    },
  };
}

/// The sides of a popover at which its arrow can stand, by variant: without one it stands below.
const ARROWS = { "": "bottom", below: "top", left: "right", right: "left" };

export function popover(facts) {
  const id = (variant) => ["popover", variant].filter(Boolean).join(".");
  const body = facts.probe("popover", "body");
  const frame = facts.frame("popover");
  const variants = Object.keys(ARROWS).filter(Boolean);
  const fill = facts.color("popoverFill", "popover", "fill");
  const arrows = Object.entries(ARROWS).map(([variant, side]) => {
    const box = facts.probe(id(variant), "arrow");
    const style = placed(facts, `popover-arrow-${side}`, box, bubbleArrow(box, side, "drawn"));
    const upright = side === "top" || side === "bottom";
    const [start, length, whole] = upright ? ["left", style.width, frame.width] : ["top", style.height, frame.height];
    if (style[start] + length / 2 !== whole / 2) throw new Error("the arrow is not in the middle");
    const { left, top, ...size } = style;
    const near = side === "bottom" ? { bottom: frame.height - top - style.height } : side === "right" ? { right: frame.width - left - style.width } : { [side]: side === "top" ? top : left };
    return { name: "arrow", source: "measured", only: [variant ? `variant:${variant}` : `!variant:${variants.join("|")}`], glyph: `popover-arrow-${side}`, style: { ...size, ...near, [start]: "50%", [upright ? "marginStart" : "marginTop"]: -length / 2, color: fill } };
  });
  return {
    source: "popover",
    plain: ["above"],
    open: [
      { what: "The shadow and the light around the glass, which the window server draws, and what shines through it" },
      { what: "Where along its side the arrow stands follows the view it points at; it is drawn in the middle" },
    ],
    root: {
      name: "popover",
      source: "measured",
      style: { position: "relative", direction: "column", padding: body.x, color: "$label" },
      when: [{ if: ["has:full-size"], style: { padding: 0 } }],
      parts: [
        { name: "body", source: "measured", style: { position: "absolute", inset: body.x, background: fill, ...continuous(facts.case("popover").parts.corners[0].radius) } },
        ...arrows,
        { name: "content", style: { position: "relative", direction: "column" }, slot: "content" },
      ],
    },
  };
}
