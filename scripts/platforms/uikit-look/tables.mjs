// UITableView: its ground in each style, the titles of its sections, and what it gives each of
// its rows. A row knows only itself, so the table (adapters/native-map/table-parts.mjs) says as
// numbers of the row whether a line follows it (`line`), whether it begins or ends a section
// (`first`, `last`), leaves room for an index (`indexed`), stands under no title (`untitled`) or in a table without lines (`bare`), and what stands before it while the
// table is edited (`editing` with `delete` or `insert`).
import { round } from "../look-facts.mjs";
import { disc, minus, plus } from "../shapes.mjs";
import { LABEL_COLUMN } from "./layout.mjs";
import { cornerAt, label, pair, text, tinted, type, unmeasured, WEIGHTS } from "./shared.mjs";

const GROUPED = "variant:grouped|inset-grouped";
const STYLES = "variant:plain|grouped|inset-grouped";
/// The application says how far the lines stand off the sides.
const INSET = "styled:rowDividerInsetCapStart|rowDividerInsetCapEnd";
const INDEXED = "list.plain.index";
export const TABLE = { plain: "list.plain", grouped: "list.grouped", inset: "list.inset-grouped" };
export const titleTop = (facts, id, words = "Title") => label(facts, id, words).frame.y;
/// The height of a row of a table, from one title to the next.
const rowHeight = (facts, id = TABLE.plain) => round(titleTop(facts, id, "Second") - titleTop(facts, id));
const cover = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };

/// Where the first row and a title of a section begin. The first row of a plain table begins at
/// its top.
const rowTop = (facts, id) => round(titleTop(facts, id) - titleTop(facts, TABLE.plain));
/// Above and below the words of a section's title, and the space before the title of a section that
/// follows another.
const around = (facts, table, line) => {
  const id = `${table}.sections`;
  const [first, second] = ["Header 0", "Header 1"].map((words) => label(facts, id, words).frame);
  const top = rowTop(facts, id);
  const above = round(second.y - top - 2 * rowHeight(facts));
  // A label that is higher than its line has the words at its end.
  const start = round(first.y + first.height - line);
  return { above: start, under: round(top - first.y - first.height), between: round(above - first.y) };
};

/// How far the sections of the inset style stand from the sides of the table.
const insetSide = (facts) => round(label(facts, TABLE.inset, "Title").frame.x - label(facts, TABLE.grouped, "Title").frame.x);

/// The line lies on the row, whose color it lets through.
const lineColor = (facts, id) => facts.color(id === TABLE.plain ? "tableLine" : "groupedTableLine", id, "line", "color", pair(facts, id, "row"));

/// The ground of a row, the space above the first section, and the round corners of a section.
export function rowGrounds(facts) {
  const { x: left, at } = facts.probe(TABLE.inset, "corner");
  const borderRadius = cornerAt(round(left - insetSide(facts)), round(at.y - rowTop(facts, TABLE.grouped)));
  const [topLeft, topRight, bottomRight, bottomLeft] = ["borderTopLeftRadius", "borderTopRightRadius", "borderBottomRightRadius", "borderBottomLeftRadius"];
  return [
    { if: [STYLES], style: { minHeight: rowHeight(facts) } },
    { if: [STYLES, "has:cell"], style: { minHeight: rowHeight(facts, `${TABLE.plain}.cells`) } },
    { if: ["variant:plain"], style: { background: facts.color("tableRow", TABLE.plain, "row") } },
    { if: [GROUPED], style: { background: facts.color("groupedTableRow", TABLE.grouped, "row") } },
    { if: [GROUPED, "has:untitled"], style: { marginTop: rowTop(facts, TABLE.grouped) } },
    { if: ["variant:inset-grouped", "has:first"], style: { [topLeft]: borderRadius, [topRight]: borderRadius } },
    { if: ["variant:inset-grouped", "has:last"], style: { [bottomLeft]: borderRadius, [bottomRight]: borderRadius } },
  ];
}

/// The color that the application gives the lines, or that of the platform.
const ofApp = (color) => ({ author: "rowDividerColor", else: color });

/// How far a line ends before the side of a row.
const lineEnd = (facts, id = TABLE.plain, inset = 0) => {
  const { x, width } = facts.probe(id, "line");
  return round(facts.frame(id).width - inset - x - width);
};

/// The lines over the whole width at both ends of a section, and the one over every row that a
/// list layout can show (`line-above`): in a section with a ground, those of the first and the last
/// row are as wide as the section. A layout that shows every line has one under the last row too
/// (`line-last`).
export function rowEdges(facts, start) {
  const { height } = facts.probe(TABLE.grouped, "top", "dark");
  const line = { ...cover, height, background: ofApp(lineColor(facts, TABLE.grouped)) };
  const edge = (name, only, at) => ({ name: `${name}-line`, only: [`has:${name}`, "!has:bare", ...only], style: { ...line, ...at } });
  return [
    edge("first", ["variant:grouped"], { bottom: "auto" }),
    edge("last", ["variant:grouped or has:line-last", GROUPED, "!has:no-line-below"], { top: "auto" }),
    {
      name: "above-line",
      only: ["has:line-above", "!variant:grouped or !has:first"],
      style: { ...line, bottom: "auto", left: start, right: lineEnd(facts), background: ofApp(lineColor(facts, TABLE.plain)) },
      when: [
        { if: [GROUPED], style: { background: line.background } },
        { if: [GROUPED, "has:first|last"], style: { left: 0, right: 0 } },
      ],
    },
  ];
}

/// What the application puts behind a chosen row ends over the line, and the color of the platform
/// covers the line too. A row that is chosen by a touch hides the line over it as well, and a row
/// that is chosen by its circle (`has:choosing`) does not.
export function chosenGround(facts) {
  const { height } = facts.probe(TABLE.plain, "line");
  const color = (id) => facts.color(id === TABLE.plain ? "tableRow" : "groupedTableRow", id, "row");
  return {
    above: {
      name: "no-line-above",
      only: [STYLES, "selected", "!has:choosing", "!has:first"],
      style: { position: "absolute", left: 0, right: 0, top: -height, height, background: color(TABLE.plain) },
      when: [{ if: [GROUPED], style: { background: color(TABLE.grouped) } }],
    },
    own: { if: [STYLES, "selected", "has:line"], style: { bottom: height } },
  };
}
const SHOWS_LINE = ["!selected or has:choosing", "!selected or slot:background"];

/// The line under a row, from where its words begin. `side` and `below` are the room the row
/// leaves after and under them. Insets of the application count from the sides of the row, which
/// is the box of `rowInsetLine`.
export function rowLine(facts, side, below) {
  const { height } = facts.probe(TABLE.plain, "line");
  const right = (id, inset) => round(lineEnd(facts, id, inset) - side);
  return {
    name: "line",
    only: ["has:line", `!${INSET}`, ...SHOWS_LINE],
    style: { position: "absolute", left: 0, right: right(TABLE.plain), bottom: -below, height, background: ofApp(lineColor(facts, TABLE.plain)) },
    when: [
      { if: [GROUPED], style: { background: ofApp(lineColor(facts, TABLE.grouped)) } },
      { if: ["variant:inset-grouped"], style: { right: right(TABLE.inset, insetSide(facts)) } },
      { if: ["variant:plain", "has:indexed"], style: { right: right(INDEXED) } },
      { if: ["has:labelled"], style: { left: LABEL_COLUMN.width + LABEL_COLUMN.gap } },
    ],
  };
}

/// The same with the insets of the application. A cell of a list layout (`has:cell`) begins its line
/// at its words whatever they say. The insets of `has:line-automatic` add to those of the platform.
export function rowInsetLine(facts, start) {
  const { height } = facts.probe(TABLE.plain, "line");
  return {
    name: "inset-line",
    only: ["has:line", INSET, ...SHOWS_LINE],
    style: {
      position: "absolute", left: { author: "rowDividerInsetCapStart", else: 0 }, right: { author: "rowDividerInsetCapEnd", else: 0 }, bottom: 0, height, background: ofApp(lineColor(facts, TABLE.plain)),
    },
    when: [
      { if: [GROUPED], style: { background: ofApp(lineColor(facts, TABLE.grouped)) } },
      { if: ["has:cell"], style: { left: start } },
      { if: ["has:line-automatic"], style: { marginStart: start, marginEnd: lineEnd(facts) } },
    ],
  };
}

/// How far a sign before a row takes its content aside. `start` is where a row begins.
export const aside = (facts, start) => round(label(facts, `${TABLE.plain}.delete`, "Title").frame.x - start);
const middle = ({ y, height }) => y + height / 2;

const EDITS = { delete: ["delete", minus, "tableDelete"], insert: ["insert", plus, "tableInsert"] };
/// The disc with the sign that deletes a row or inserts one, in a box of its size.
export function editMark(facts, name) {
  const [table, shape, token] = EDITS[name];
  const id = `${TABLE.plain}.${table}`;
  const mark = facts.probe(`${TABLE.plain}.delete`, "disc", "dark");
  const sign = facts.probe(id, "sign");
  const glyph = `edit${name[0].toUpperCase()}${name.slice(1)}`;
  if (!facts.glyphs.editDisc) facts.glyph("editDisc", disc(mark, "drawn"));
  if (!facts.glyphs[glyph]) facts.glyph(glyph, shape(sign, "drawn"));
  return {
    name,
    style: { position: "relative", shrink: 0, width: mark.width, height: mark.height },
    parts: [
      { name: "disc", glyph: "editDisc", style: { ...cover, color: facts.color(token, id, "disc", "color") } },
      { name: "sign", glyph, style: { position: "absolute", left: round(sign.x - mark.x), top: round(sign.y - mark.y), width: sign.width, height: sign.height, color: facts.color("editSign", id, "sign", "color") } },
    ],
  };
}

/// The disc before a row that deletes it, or that inserts another one. The row moves aside for
/// it, and as far without one.
export function editSign(facts, start) {
  const gone = `${TABLE.plain}.delete`;
  const mark = facts.probe(gone, "disc", "dark");
  // Its middle is as far from that of the row in rows of every height.
  const place = { position: "absolute", left: round(mark.x - start), top: "50%", marginTop: round(middle(mark) - middle(label(facts, gone, "Title").frame) - mark.height / 2) };
  const parts = Object.keys(EDITS).map((name) => {
    const { shrink: _alone, ...one } = editMark(facts, name).style;
    return { ...editMark(facts, name), only: [`has:${name}`], style: { ...one, ...place } };
  });
  return {
    name: "edit",
    only: ["has:editing"],
    style: { position: "relative", alignSelf: "stretch", shrink: 0, width: aside(facts, start) },
    parts,
  };
}

/// The title over a section.
export function sectionHeader(facts) {
  const title = label(facts, `${TABLE.plain}.sections`, "Header 0");
  const { height: line } = label(facts, `${TABLE.grouped}.sections`, "Header 0").frame;
  const [plain, grouped] = [TABLE.plain, TABLE.grouped].map((table) => around(facts, table, line));
  // The room that UIKit leaves over a title of a plain table is the same as in a List of SwiftUI.
  const { y: apart } = facts.case("list.plain.prominent").parts.places.headers[0];
  return {
    source: "tableHeader",
    open: [unmeasured("The smaller text under a section: UIKit has one class for both, and which one it is depends on the place in the table")],
    root: {
      name: "header",
      type: "header",
      source: "measured",
      style: { position: "relative", width: "fill", ...type(facts, "tableHeader", title) },
      when: [
        { if: ["slot:title"], style: { paddingX: title.frame.x } },
        { if: ["slot:title", "variant:plain"], style: { alignItems: "center", paddingTop: round(plain.above - apart), paddingBottom: plain.under } },
        { if: ["slot:title", GROUPED], style: { alignItems: "end", paddingTop: grouped.above, paddingBottom: grouped.under } },
        { if: ["variant:plain"], style: { marginTop: apart } },
        ...(grouped.between ? [{ if: [GROUPED, "has:below"], style: { marginTop: grouped.between } }] : []),
        // The heights of the application: a title stands in the middle of its own, or at its end.
        { if: ["has:height"], style: { height: { times: "height", dp: 1 } } },
        { if: ["variant:plain", "has:room-above"], style: { marginTop: { times: "room-above", dp: 1 } } },
        { if: [GROUPED, "has:below", "has:footer-height"], style: { marginTop: { times: "footer-height", dp: 1 } } },
      ],
      parts: [
        { name: "background", style: cover, when: [{ if: ["variant:inset-grouped"], style: { left: -insetSide(facts), right: -insetSide(facts) } }], slot: "background" },
        { name: "content", style: { position: "relative" }, slot: "content" },
        text("title", "title", { position: "relative", lineHeight: line }),
      ],
    },
  };
}

/// The letters beside the table that lead to its sections, around the middle of its height.
function index(facts) {
  const [above, word] = ["A", "B"].map((letter) => facts.probe(INDEXED, `words.${letter}`));
  const { width } = facts.frame(INDEXED);
  // The middle of the letter is as far from the side as the column is wide by half.
  const middle = round(word.x + word.width / 2);
  return {
    name: "index",
    only: ["slot:index"],
    style: { position: "absolute", top: 0, bottom: 0, right: 0, width: round(2 * (width - middle)), direction: "column", justifyContent: "center" },
    parts: [
      {
        name: "letter",
        style: { justifyContent: "center", whiteSpace: "nowrap", lineHeight: round(word.y - above.y), fontSize: word.fontSize, fontWeight: WEIGHTS[word.weight], color: tinted(facts, "tableIndex", INDEXED, "words.B", "color") },
        repeat: "slot:index",
        slot: "item",
      },
    ],
  };
}

/// The table, or the List of SwiftUI, whose sections (`has:sections`) keep their own space. A view
/// the application puts behind the rows covers the ground.
export function list(facts) {
  const { height } = facts.frame(TABLE.grouped);
  const under = round(height - rowTop(facts, TABLE.grouped) - 2 * rowHeight(facts));
  return {
    source: "tableView",
    hands: ["first", "last", ...["Color", "InsetCapStart", "InsetCapEnd"].map((name) => `style:rowDivider${name}`)],
    open: [
      unmeasured("A list that names no style of a UITableView or of a List", `!${STYLES}|inset`),
      { if: ["slot:index"], what: "An index longer than the table, which UIKit shortens with dots" },
      unmeasured("The index of a table with grounds under its sections", "slot:index", GROUPED),
    ],
    root: {
      name: "list",
      source: "measured",
      style: { position: "relative", direction: "column", width: "fill", background: "$systemGroupedBackground" },
      when: [
        { if: ["variant:plain|inset"], style: { background: facts.color("tableGround", TABLE.plain, "ground") } },
        { if: [GROUPED], style: { background: facts.color("groupedTableGround", TABLE.grouped, "ground") } },
        { if: [GROUPED, "!has:sections"], style: { paddingBottom: under } },
      ],
      parts: [
        { name: "background", style: cover, slot: "background" },
        { name: "items", style: { position: "relative", direction: "column", width: "fill" }, when: [{ if: ["variant:inset-grouped", "!has:sections"], style: { paddingX: insetSide(facts) } }], slot: "content" },
        index(facts),
      ],
    },
  };
}
