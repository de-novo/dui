// The looks that UIKit names for the content of a row (UIListContentConfiguration) and for its ground
// (UIBackgroundConfiguration). The converter says each as a number of the row: `content-header` for
// `header()`, `background-clear` for `clear()`. The host draws each content
// alone and with a picture and a second text. UIKit answers for the room around and between the
// parts, the labels for their fonts and colors.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { cornerAt, label, type } from "./shared.mjs";

const FAMILIES = [
  "cell",
  "subtitle-cell",
  "value-cell",
  "sidebar-cell",
  "sidebar-subtitle-cell",
  "accompanied-sidebar-cell",
  "accompanied-sidebar-subtitle-cell",
  "sidebar-header",
  "header",
  "footer",
  "plain-header",
  "plain-footer",
  "grouped-header",
  "grouped-footer",
  "prominent-inset-grouped-header",
  "extra-prominent-inset-grouped-header",
];
/// The cases that show the plain contents, which had names before the others: alone, and with the
/// second text under the first.
const ALONE = { cell: "list-row", "subtitle-cell": "list-row", "value-cell": "list-row" };
const STACKED = { "subtitle-cell": "list-row.subtitle-full", "value-cell": "list-row.value-below" };
/// The rows with one text beside the other: a value, unless the application says otherwise.
const BESIDE = [["has:side-by-side"], ["has:content-value-cell", "!has:stacked"]];

const tokenOf = (family, part) => `list${family.replaceAll(/(?:^|-)([a-z])/g, (_, letter) => letter.toUpperCase())}${part}`;

/// The color of the picture before a content, where it is not the tint: in a sidebar on an iPhone it has
/// the color of the title. Mac Catalyst writes the title in a see-through black and the picture in a full one.
function pictureColor(facts, id, title) {
  const seen = (one) => facts.case(one).scenes.light.measured.icon;
  if (seen(id) === undefined || seen(id) === seen("list-row.image")) return {};
  if (seen(id) !== title.color.light.slice(0, "#rrggbb".length)) throw new Error(`${id}: the picture has neither the tint nor the title's color`);
  return { color: "$label" };
}

/// What one content has of its own, by the part of the row that it belongs to.
function contentOf(facts, family) {
  const [alone, stacked] = [ALONE[family] ?? `list-row.${family}`, STACKED[family] ?? `list-row.${family}-full`];
  const [title, detail] = [label(facts, alone, "Title"), label(facts, stacked, "Detail")];
  const { margins, imageToText, textBelow } = facts.case(stacked).parts;
  const is = `has:content-${family}`;
  // A cell leaves at least 8 points at its sides, whatever margins its content asks for.
  const start = title.frame.x;
  // UIKit adds up the heights of the texts in whole points and centers them in the sum.
  const root = { minHeight: facts.frame(alone).height, paddingStart: start, paddingEnd: round(margins.trailing + start - margins.leading), paddingTop: margins.top, paddingBottom: margins.bottom };
  return {
    root: [
      { if: [is], style: { ...root, ...type(facts, tokenOf(family, "Title"), title) } },
      { if: [is, "slot:supporting-text"], style: { minHeight: facts.frame(stacked).height } },
    ],
    leading: [{ if: [is], style: { marginEnd: imageToText, ...pictureColor(facts, stacked, title) } }],
    title: [{ if: [is], style: { lineHeight: title.frame.height } }],
    supporting: [{ if: [is], style: { ...type(facts, tokenOf(family, "Detail"), detail), lineHeight: detail.frame.height, marginTop: textBelow } }],
  };
}

/// The entries that the contents add to each part of a row: `{ root, leading, title, texts, supporting }`.
export function rowContents(facts) {
  const contents = FAMILIES.map((family) => contentOf(facts, family));
  const entries = (part) => contents.flatMap((content) => content[part]);
  const beside = (style) => BESIDE.map((conditions) => ({ if: conditions, style }));
  const { height } = facts.frame("list-row.value-full");
  const { textBeside } = facts.case("list-row.value-full").parts;
  return {
    root: [...entries("root"), ...beside({ minHeight: height })],
    leading: entries("leading"),
    title: entries("title"),
    texts: beside({ direction: "row", alignItems: "baseline", justifyContent: "spaceBetween" }),
    supporting: [...entries("supporting"), ...beside({ marginTop: 0, marginStart: textBeside })],
  };
}

const NONE = { background: "#00000000" };

/// The entries that the grounds add to a row. A ground of the table's own comes before the color of
/// a chosen row, a ground without a color of its own after it.
export function rowBackgrounds(facts) {
  const chosen = "list-row.background-sidebar-selected";
  // The capsule of a chosen row in a sidebar: its corners are circles, or as round as the row allows.
  const { x, at } = facts.probe(chosen, "corner");
  return {
    under: [
      { if: ["has:background-plain"], style: { background: facts.color("tableRow", "list-row.background-plain", "background", "color") } },
      { if: ["has:background-grouped"], style: { background: facts.color("groupedTableRow", "list-row.background-grouped", "background", "color") } },
    ],
    over: [
      { if: ["has:background-clear|background-sidebar"], style: NONE },
      { if: ["has:background-sidebar", "selected"], style: { background: facts.color("sidebarRowChosen", chosen, "background", "color"), borderRadius: cornerAt(x, at.y) } },
    ],
  };
}
