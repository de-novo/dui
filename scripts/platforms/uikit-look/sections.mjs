// A section of a List of SwiftUI: its title, its rows with the ground and the lines around them,
// and its footer. The places come from the layout of the collection view that SwiftUI makes, the
// texts and colors from the pictures. A row places its own content (list.mjs).
import { round, cornerAt, uikitFont as font, uikitLabel as label, uikitPair as pair, uikitOpen as unmeasured, uikitWeight } from "../../../target/look-tools/look-facts.cjs";
import { LABEL_COLUMN } from "./layout.mjs";
import { step } from "./outline.mjs";
import { aside } from "./tables.mjs";

const caseOf = (variant, example = "") => `list.${variant}.swiftui${example}`;
const [INSET_GROUPED, GROUPED, PLAIN, INSET] = ["inset-grouped", "grouped", "plain", "inset"].map((one) => caseOf(one));
const GROUNDS = "variant:inset-grouped|grouped";
const FLAT = "variant:plain|inset";
const UNCHOSEN = ["!item:selected", "!next:selected"];
/// UIKit sets the letters of its own texts wider than the Mac does; the texts SwiftUI puts into a
/// list stand as on the Mac. A title in the same font with that much less room between its
/// letters gives the same picture.
const PLAIN_SPACING = { letterSpacing: 0 };

const places = (facts, id) => facts.case(id).parts.places;
const endY = ({ y, height }) => y + height;

/// The space above and under a section that has no title or footer there. The second section of
/// the case has no title and follows one without a footer; the third follows a footer.
function spaces(facts) {
  const { rows, footers } = places(facts, GROUPED);
  const alone = places(facts, caseOf("grouped", "-chosen")).rows;
  const above = rows[3].y - endY(footers[0]);
  return {
    first: alone[0].y,
    above,
    under: round(rows[2].y - endY(rows[1]) - above),
    last: round(facts.frame(caseOf("grouped", "-chosen")).height - endY(alone.at(-1))),
  };
}

/// A title or a footer: its text on one line at the measured place. `words` is its font.
function heading({ name, slot, at, only = [], words: { x, y, height, ...look }, when }) {
  return {
    name,
    only: [`slot:${slot}`, ...only],
    style: { ...PLAIN_SPACING, height: at.height, paddingTop: round(y - at.y), paddingX: round(x - at.x), whiteSpace: "nowrap", lineHeight: height, ...look },
    ...(when ? { when } : {}),
    slot,
  };
}

/// The title has the font of the title of a table's section, in the middle of its room.
function titleWords(facts, at) {
  const { frame, font: own } = label(facts, "list.grouped.sections", "Header 0");
  const color = facts.color("listSectionText", GROUPED, "header", "color", pair(facts, GROUPED, "ground"));
  return { x: at.x + frame.x, y: at.y + (at.height - frame.height) / 2, height: frame.height, ...font({ font: own }), color };
}

/// The title of a section that is said to stand out: an iPhone writes it with 20 points instead of
/// 17 and as high as that makes the line, and Mac Catalyst as any other.
function standingOut(facts, at) {
  const id = "list.grouped.prominent";
  const [own] = places(facts, id).headers;
  const larger = round(own.height - at.height);
  const color = facts.color("listSectionProminentText", id, "header", "color", pair(facts, GROUPED, "ground"));
  const size = larger > 0 ? { height: own.height, fontSize: 20, lineHeight: round(label(facts, "list.grouped.sections", "Header 0").frame.height + larger) } : {};
  return { if: ["has:prominent"], style: { ...size, color } };
}

function footerWords(facts) {
  const word = facts.probe(GROUPED, "footer");
  const color = facts.color("listSectionText", GROUPED, "footer", "color", pair(facts, GROUPED, "ground"));
  return { x: word.x - word.bearing, y: word.y - word.top, height: word.lineHeight, fontSize: word.fontSize, fontWeight: uikitWeight(word.weight), color };
}

/// The line under a row, from where its words begin to as far from the other side.
function rowLine(facts, id, token) {
  const { x, width, height } = facts.probe(id, "line");
  const [row] = places(facts, id).rows;
  return {
    left: round(x - row.x),
    style: { position: "absolute", right: round(row.x + row.width - x - width), bottom: 0, height },
    color: facts.color(token, id, "line", "color", pair(facts, id, "row")),
  };
}

/// The room of a label's icon, which its text and a line under it begin after.
const ICON_ROOM = LABEL_COLUMN.width + LABEL_COLUMN.gap;

/// The line that a row of the app shows, which may lie in another row. The app can hide it from
/// either side, give it a color, and say where it begins and ends, from where the content begins.
function line(facts, id, token, only) {
  const { left, style, color } = rowLine(facts, id, token);
  const from = (start) => ({ times: "item:depth", dp: step(facts), plus: round(start) });
  const sign = aside(facts, left);
  const reach = (plus = 0) => ({ right: "auto", width: { times: "item:line-end", dp: 1, plus } });
  return {
    name: "line",
    only: [...only, "!item:has:no-line-below", "!next:has:no-line-above", ...UNCHOSEN],
    style: { ...style, left: from(left) },
    when: [
      { if: ["item:has:line-start"], style: { paddingStart: { times: "item:line-start", dp: 1 } } },
      { if: ["item:has:line-end"], style: reach() },
      // It begins under the text of a label, not under its icon.
      { if: ["item:has:labelled", "!item:has:line-start"], style: { left: from(left + ICON_ROOM) } },
      { if: ["item:has:labelled", "!item:has:line-start", "item:has:line-end"], style: reach(-ICON_ROOM) },
      // Nor under the signs that stand before a row while the list is edited.
      { if: ["item:has:editing|choosing"], style: { left: from(left + sign) } },
      { if: ["item:has:editing", "item:has:choosing"], style: { left: from(left + 2 * sign) } },
    ],
    parts: [{ name: "paint", style: { width: "fill", height: "fill", background: ofRow(color) } }],
  };
}

/// The color that the app gives the lines of a row, or that of the platform.
const ofRow = (color) => ({ author: "item:rowDividerColor", else: color });

/// The lines over the whole width at both ends of a grouped section. Under a label the last one
/// begins at its text, as the lines between the rows do.
const edge = (facts, end, hidden, side) => ({
  name: "edge",
  only: ["variant:grouped", end, `!item:has:${hidden}`],
  style: { position: "absolute", left: 0, right: 0, ...side, height: facts.probe(GROUPED, "bottom", "dark").height, background: ofRow(rowLine(facts, GROUPED, "groupedTableLine").color) },
  when: end === "last" ? [{ if: ["item:has:labelled", "!item:has:line-start"], style: { left: rowLine(facts, GROUPED, "groupedTableLine").left + ICON_ROOM } }] : [],
});

/// What a row that stands in such a section (`has:sectioned`) has of its own.
export function sectionedRow(facts) {
  // The second row holds a bar as wide as SwiftUI leaves room for in this style.
  const id = caseOf("inset-grouped", "-rows");
  const [, row] = places(facts, id).rows;
  const content = facts.probe(id, "content");
  return { if: ["has:sectioned"], style: { ...PLAIN_SPACING, minHeight: row.height, paddingEnd: round(row.x + row.width - content.x - content.width) } };
}

/// The rows over the ground of the section, with the lines between them.
function rows(facts) {
  const [row] = places(facts, INSET_GROUPED).rows;
  const { x, at } = facts.probe(INSET_GROUPED, "corner");
  return {
    name: "rows",
    style: { position: "relative", direction: "column" },
    when: [
      { if: [GROUNDS], style: { background: facts.color("groupedTableRow", GROUPED, "row") } },
      { if: ["variant:inset-grouped"], style: { borderRadius: cornerAt(round(x - row.x), round(at.y - row.y)), overflow: "hidden" } },
    ],
    parts: [
      {
        name: "place",
        repeat: "slot:content",
        style: { position: "relative", direction: "column", width: "fill" },
        parts: [
          { name: "item", style: { direction: "column" }, slot: "item" },
          line(facts, GROUPED, "groupedTableLine", [GROUNDS, "!last"]),
          line(facts, PLAIN, "tableLine", [FLAT, "!last"]),
          line(facts, PLAIN, "tableLine", ["variant:plain", "last"]),
          line(facts, INSET, "tableLine", ["variant:inset", "last", "!slot:footer"]),
          edge(facts, "first", "no-line-above", { top: 0 }),
          edge(facts, "last", "no-line-below", { bottom: 0 }),
        ],
      },
    ],
  };
}

/// The space above and under a section in the styles with grounds, and above a title elsewhere.
const around = (facts) => {
  const { first, above, under, last } = spaces(facts);
  const { headers } = places(facts, PLAIN);
  return [
    { if: ["variant:inset-grouped"], style: { paddingX: places(facts, INSET_GROUPED).rows[0].x } },
    { if: [GROUNDS, "!slot:title"], style: { paddingTop: above } },
    { if: [GROUNDS, "!slot:title", "has:first"], style: { paddingTop: first } },
    { if: [GROUNDS, "!slot:footer"], style: { paddingBottom: under } },
    { if: [GROUNDS, "!slot:footer", "has:last"], style: { paddingBottom: last } },
    { if: [FLAT, "slot:title"], style: { paddingTop: headers[0].y } },
  ];
};

function footerLine(facts) {
  const { left, style, color } = rowLine(facts, PLAIN, "tableLine");
  return { name: "line", style: { ...style, left, background: color } };
}

/// The footer of a plain list, which SwiftUI makes a row like the others.
function footerRow(facts) {
  const row = places(facts, PLAIN).rows[2];
  const { frame, font: own } = label(facts, "list-row", "Title");
  return {
    name: "footer",
    only: ["slot:footer", "variant:plain"],
    style: { position: "relative", height: row.height, alignItems: "center", paddingX: frame.x, whiteSpace: "nowrap" },
    parts: [{ name: "text", style: { ...PLAIN_SPACING, ...font({ font: own }), lineHeight: frame.height, color: "$label" }, slot: "footer" }, footerLine(facts)],
  };
}

export function listSection(facts) {
  const { headers, footers } = places(facts, GROUPED);
  return {
    source: "section",
    hands: ["number:sectioned=1"],
    open: [
      unmeasured("The ground of a chosen row in a section with a ground of its own, where Mac Catalyst keeps the color of the other rows", GROUNDS),
    ],
    root: {
      name: "section",
      source: "measured",
      style: { direction: "column", width: "fill" },
      when: around(facts),
      parts: [
        heading({ name: "header", slot: "title", at: headers[0], words: titleWords(facts, headers[0]), when: [standingOut(facts, headers[0])] }),
        rows(facts),
        heading({ name: "footer", slot: "footer", at: footers[0], only: ["!variant:plain"], words: footerWords(facts) }),
        footerRow(facts),
      ],
    },
  };
}
