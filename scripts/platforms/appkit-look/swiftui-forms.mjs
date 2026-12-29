// The forms of SwiftUI: rows under each other, with the titles of the fields in a column of their
// own, or groups of rows on cards. In a card a row has its title at its start and its value at its
// end, whatever the control looks like elsewhere.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { text } from "./shared.mjs";

const [COLUMNS, FIELDS, CARDS, SECTIONS] = ["form-swiftui", "form-fields-swiftui", "form.grouped-swiftui", "form.grouped-sections-swiftui"];
const GROUPED = "variant:grouped";
const CHECKBOX = "checkbox.swiftui-swiftui-regular-checked";
/// The number that a form with cards has and hands to its sections, their rows and what is in those.
export const CARDS_HANDED = "number:sections";
/// A section, a row or a control on a card.
export const IN_CARD = "has:sections";

const card = (facts) => facts.probe(CARDS, "card");
/// The room around the content of a row: the line between two rows begins where their titles do.
const inset = (facts) => facts.probe(CARDS, "line").x - card(facts).x;

/// The room between the rows of a form in columns: its height but for the two boxes.
function rowGap(facts) {
  const [rows, row] = [COLUMNS, CHECKBOX].map((id) => facts.case(id).geometry.fittingSize.height);
  return rows - 2 * row;
}

export function form(facts) {
  const [title, field] = ["title", "field"].map((name) => facts.probe(FIELDS, name));
  const { x, y } = card(facts);
  const tracks = ["auto", { fr: 1 }];
  return {
    source: "form",
    hands: [CARDS_HANDED],
    root: {
      name: "form",
      source: "measured",
      style: { direction: "column", alignItems: "start", gap: rowGap(facts), color: "$label" },
      when: [
        { if: ["has:titled"], style: { display: "grid", width: "fill", alignItems: "center", alignContent: "center", gridTemplateColumns: { kind: "tracks", tracks }, columnGap: field.x - title.x - title.width } },
        { if: [GROUPED], style: { width: "fill", alignItems: "stretch", paddingX: x, paddingY: y } },
      ],
      parts: [
        { name: "sections", only: [GROUPED], style: { direction: "column", alignItems: "stretch", gap: sectionGap(facts) }, slot: "content" },
        { name: "row", only: [`!${GROUPED}`], repeat: "slot:content", style: { minWidth: 0 }, when: [{ if: ["has:titled", "!odd"], style: { justifySelf: "end" } }, { if: ["has:titled", "odd"], style: { direction: "column", alignItems: "stretch" } }], parts: [{ name: "item", slot: "item" }] },
      ],
    },
  };
}

/// The radius of a card from what its corner leaves free of a box around it.
function cardCorner(facts) {
  const { width, height, area } = facts.probe(CARDS, "cardCorner");
  return Math.round(Math.sqrt((width * height - area) / (1 - Math.PI / 4)));
}

const sectionGap = (facts) => {
  const [first, second] = ["firstCard", "secondCard"].map((name) => facts.probe(SECTIONS, name));
  return Math.round(second.y - first.y - first.height);
};

/// The parts of a section on a card: its title above, its rows, and its footer under them.
export function cardSection(facts) {
  const first = facts.probe(SECTIONS, "firstCard");
  const paddingX = inset(facts);
  const [title, footer] = ["title", "footer"].map((name) => facts.probe(SECTIONS, name));
  const { y } = card(facts);
  const above = round(first.y - y - title.lineHeight);
  return {
    name: "card-section",
    source: "measured",
    only: [IN_CARD],
    style: { direction: "column", gap: above },
    parts: [
      { ...text("card-title", "title"), only: ["slot:title"], style: { whiteSpace: "nowrap", paddingX, fontWeight: 600 } },
      {
        name: "card",
        style: { direction: "column", borderRadius: cardCorner(facts), background: facts.color("formCard", CARDS, "card", "color") },
        parts: [
          {
            name: "card-row",
            repeat: "slot:content",
            style: { direction: "column", paddingX },
            parts: [
              { name: "card-line", only: ["!first"], style: { height: facts.probe(CARDS, "line").height, background: facts.color("formLine", CARDS, "lineColor") } },
              { name: "card-item", style: { direction: "column" }, slot: "item" },
            ],
          },
        ],
      },
      { ...text("card-footer", "footer"), only: ["slot:footer"], style: { paddingX, fontSize: footer.fontSize, color: facts.color("formFooter", SECTIONS, "footer", "color") } },
    ],
  };
}

/// A row of a card: its content in the room between the lines.
export const cardRow = (facts) => ({ if: [IN_CARD], style: { minHeight: 0, paddingStart: 0, paddingEnd: 0, paddingY: inset(facts) } });

/// What a row holds takes all of its width.
export const inCardRow = { if: [IN_CARD], style: { grow: 1, minWidth: 0, direction: "column", alignItems: "stretch" } };

/// A switch in a row of a card: its title begins the row and its track ends it, around the middle of
/// the row and of half the line under it.
export function cardSwitch(facts) {
  const { y } = card(facts);
  const knob = facts.probe(CARDS, "on");
  const line = facts.probe(CARDS, "line").y;
  return {
    row: { if: [IN_CARD], style: { width: "fill", justifyContent: "spaceBetween", height: round(line - y - 2 * inset(facts)) } },
    track: { if: [IN_CARD], style: { marginTop: round(2 * (knob.y + knob.height / 2) - y - line) } },
  };
}

/// A field in a row of a card has no box: its title begins the row and its text ends it.
export function cardField(look) {
  const { root } = look;
  root.when = [...root.when, { if: [IN_CARD], style: { width: "fill", height: "auto", paddingStart: 0, paddingEnd: 0, borderRadius: 0, background: "#00000000", boxShadow: "none", justifyContent: "spaceBetween" } }];
  root.parts = root.parts.map((part) => (part.name === "placeholder" ? { ...part, only: [...(part.only ?? []), `!${IN_CARD}`] } : part));
  root.parts.unshift({ ...text("row-title", "placeholder"), only: [IN_CARD] });
  return look;
}
