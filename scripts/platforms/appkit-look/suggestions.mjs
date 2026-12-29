// The suggestions under a text field that is being edited: a list of sections, each a title over rows.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { plain, text } from "./shared.mjs";

const id = (part = "", size = "regular") => ["suggestion-list", part, size].filter(Boolean).join("-");
/// AppKit has one list for the two smaller sizes of a field and one for the others.
const SMALL = ["mini", "small"].map((size) => `size:${size}`);
const small = (style, ...more) => SMALL.map((size) => ({ if: [size, ...more], style }));
const label = (facts, name, at = 0) => facts.case(name).parts.labels[at];
const radius = (facts, at) => facts.case(id()).parts.corners[at].radius;
const CONTINUOUS = Object.fromEntries(["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map((at) => [`corner${at}Shape`, "continuous"]));

/// The room above the first row and under the last one, which also stays beside the chosen row.
const inset = (facts) => facts.probe(id("highlighted"), "highlight").x;
const start = (facts) => label(facts, id()).frame.x;

/// The list of SwiftUI, which it opens under the search field of a toolbar. Its background is a
/// material over what is behind the window, so its colors stay those of the other list.
const BAR = "variant:toolbar";
const bar = (part = "") => ["suggestion-list.toolbar", part].filter(Boolean).join("-");
function barRows(facts) {
  const box = facts.probe(bar("highlighted"), "highlight");
  const words = facts.probe(bar("highlighted"), "chosenWords");
  // The letters begin half a point after the text does.
  return { side: box.x, height: box.height, start: round(words.x - 0.5 - box.x), radius: Math.round(Math.sqrt((box.width * box.height - box.area) / (4 - Math.PI))) };
}

export function suggestionList(facts) {
  const { side } = barRows(facts);
  return {
    source: "suggestions",
    hands: ["size", "variant"],
    plain: plain([]),
    open: [
      { if: [BAR], what: "The colors, which shine through from behind the window, and the corners of that window; those of the list of AppKit are drawn" },
      { what: "The shadow around the list, which the window server draws, and what shines through it" },
    ],
    root: {
      name: "list",
      source: "measured",
      style: { direction: "column", padding: inset(facts), borderRadius: radius(facts, 0), background: facts.color("suggestionListFill", id(), "fill"), color: facts.color("suggestionListText", id(), "words", "color"), overflow: "hidden" },
      when: [{ if: [BAR], style: { padding: side } }],
      parts: [{ name: "sections", style: { direction: "column", width: "fill" }, slot: "content" }],
    },
  };
}

export function suggestionSection(facts) {
  const title = label(facts, id("header"));
  const { height, start: from } = barRows(facts);
  const next = label(facts, id("header"), 1).frame.y - label(facts, id()).frame.y;
  return {
    source: "suggestions",
    hands: ["size", "variant"],
    plain: plain([]),
    root: {
      name: "section",
      source: "measured",
      style: { direction: "column", width: "fill" },
      parts: [
        {
          name: "title",
          source: "measured",
          only: ["slot:title"],
          style: { height: next, paddingTop: title.frame.y - inset(facts), paddingX: start(facts) - inset(facts), whiteSpace: "nowrap", fontSize: title.font.pointSize, fontWeight: title.font.weight, lineHeight: title.frame.height, color: facts.color("suggestionListTitle", id("header"), "title", "color") },
          when: [{ if: [BAR], style: { height, paddingTop: 0, paddingX: from, alignItems: "center", fontWeight: 600 } }],
          slot: "title",
        },
        { name: "rows", style: { direction: "column", width: "fill" }, slot: "content" },
      ],
    },
  };
}

/// One suggestion: its picture, its title, and a second line in smaller letters.
export function suggestion(facts) {
  const line = (size) => {
    const { frame, font } = label(facts, id("", size));
    return { fontSize: font.pointSize, lineHeight: frame.height };
  };
  const second = label(facts, id("second"), 1);
  const picture = facts.case(id("icon")).parts.images[0].frame;
  const gap = (size) => round(label(facts, id("icon", size)).frame.x - picture.x - picture.width);
  // Under a small field AppKit moves the picture of a row with two lines out of the list.
  const astray = facts.case(id("second-icon", "small")).parts.images[0].frame.x - picture.x;
  const row = barRows(facts);
  const ink = { color: facts.color("suggestionListChosenText", id("highlighted"), "chosenWords", "color") };
  return {
    source: "suggestions",
    plain: plain(small({})),
    root: {
      name: "row",
      source: "measured",
      style: { width: "fill", alignItems: "center", paddingY: label(facts, id()).frame.y - inset(facts), paddingX: start(facts) - inset(facts), whiteSpace: "nowrap", ...line("regular") },
      when: [
        ...small(line("small")),
        { if: ["hovered"], style: { ...ink, background: facts.color("suggestionListChosen", id("highlighted"), "highlightFill"), borderRadius: radius(facts, 1), ...CONTINUOUS } },
        { if: [BAR], style: { height: row.height, paddingX: row.start } },
        // A picture makes the row half a point higher.
        { if: [BAR, "slot:icon"], style: { height: round(row.height + facts.probe(bar("icon"), "words").y - facts.probe(bar(), "words").y) } },
        { if: [BAR, "hovered"], style: { background: facts.color("suggestionBarChosen", bar("highlighted"), "highlightFill"), borderRadius: row.radius } },
      ],
      parts: [
        {
          name: "icon",
          source: "measured",
          only: ["slot:icon"],
          style: { width: picture.width, height: picture.height, marginEnd: gap("regular") },
          when: [...small({ marginEnd: gap("small") }), ...small({ marginStart: astray, marginEnd: -astray - picture.width }, "slot:subtitle")],
          slot: "icon",
        },
        {
          name: "words",
          style: { direction: "column", grow: 1 },
          parts: [
            text("label", "label"),
            text("content", "content"),
            {
              name: "subtitle",
              source: "measured",
              only: ["slot:subtitle"],
              style: { fontSize: second.font.pointSize, lineHeight: second.frame.height, color: facts.color("suggestionListSecond", id("second"), "second", "color") },
              when: [{ if: ["hovered"], style: ink }],
              slot: "subtitle",
            },
          ],
        },
      ],
    },
  };
}

/// A field with its suggestions under it: `side` past both ends of it, and `below` its lower edge.
export function withSuggestions(look, facts, part = "", hands = ["size"]) {
  const list = (name, only, use) => {
    const { side, below } = facts.case(name).parts.field;
    return {
      name: "suggestions",
      source: "measured",
      only: ["slot:suggestions", ...only],
      style: { position: "absolute", width: "auto", top: "100%", left: -side, right: -side, marginTop: below },
      use: { kind: "suggestion-list", slots: { content: "suggestions" }, ...use },
    };
  };
  look.hands = hands;
  look.root.style.position = "relative";
  look.root.parts.push(
    list(id(part), [`!${BAR}`, "!size:mini|small"]),
    list(id(part, "small"), [`!${BAR}`, "size:mini|small"], { size: "small" }),
    list(bar(), [BAR], { variant: "toolbar" }),
  );
  return look;
}
