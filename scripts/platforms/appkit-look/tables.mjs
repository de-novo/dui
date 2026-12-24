// Tables: the header with its columns, and the rows with what the table draws behind them.
// The table draws the bands, the chosen rows and the lines, because those of neighbouring rows
// touch; a row places its cells and colors its text.
import { round } from "./facts.mjs";
import { DRAWN } from "./marks.mjs";
import { text } from "./shared.mjs";
import { bareLine, edge, headerLine, noLastLine, sharedEnd, sharedRoom, sharedWidth, titleEnd } from "./table-columns.mjs";
import { outlineArrows, outlineCell, outlineTitle, perLevel } from "./outline-rows.mjs";
import { chevron } from "../shapes.mjs";

/// AppKit's own styles; a table that names none is inset.
const STYLES = { inset: "table", plain: "table.plain", "full-width": "table.full-width", "source-list": "table.source-list" };
const EDGE = ["!variant:plain|full-width"];
const SIDEBAR = ["variant:source-list"];

const bottom = ({ y, height }) => y + height;
const parts = (facts, id) => facts.case(id).parts;

/// The measures of one style: the room at the sides and above the rows, and that before the
/// text of the first and the following columns and after each.
function measures(facts, id) {
  const { columns, cells, header, rows, labels } = parts(facts, id);
  const label = labels.find((one) => one.text === "Beta").frame;
  const pad = label.x - cells[0].x;
  return {
    side: columns[0].x,
    above: rows[0].y - bottom(header),
    first: cells[0].x - columns[0].x + pad,
    next: cells[1].x - columns[1].x + pad,
    after: columns[0].width - (cells[0].x - columns[0].x) - cells[0].width - pad,
    end: columns[1].width - (cells[1].x - columns[1].x) - cells[1].width - pad,
    pad,
  };
}

/// An outline in a sidebar has its columns closer together. Its first cell ends where a cell
/// without an arrow ends.
const OF_TREE = ["has:tree", "variant:source-list"];
function sidebarTree(facts) {
  const { columns, cells } = parts(facts, "table.source-list-outline");
  const { pad } = measures(facts, STYLES.inset);
  const after = (at) => columns[at].x + columns[at].width - cells[at].x - cells[at].width - pad;
  return { next: cells[1].x - columns[1].x + pad, after: after(0), end: after(1) };
}

/// The room around a cell's text, by style, for a part that repeats the columns.
function columnRoom(facts) {
  const { first, next, after, end } = measures(facts, STYLES.inset);
  const plain = measures(facts, STYLES.plain);
  const tree = sidebarTree(facts);
  return {
    style: { paddingStart: next, paddingEnd: after },
    when: [
      { if: ["first"], style: { paddingStart: first } },
      { if: ["last"], style: { paddingEnd: end } },
      { if: ["first", "variant:plain"], style: { paddingStart: plain.first } },
      { if: ["last", "variant:plain"], style: { paddingEnd: plain.end } },
      { if: OF_TREE, style: { paddingStart: tree.next, paddingEnd: tree.after } },
      { if: ["first", ...OF_TREE], style: { paddingStart: first } },
      { if: ["last", ...OF_TREE], style: { paddingEnd: tree.end } },
    ],
  };
}

const across = (style) => ({ position: "absolute", left: 0, right: 0, ...style });

/// The corner of a band or of the chosen rows, from the area that a band covers.
export function bandCorner(facts) {
  const { width, height, area } = facts.probe("table-striped", "band");
  return round(Math.sqrt((width * height - area) / (4 - Math.PI)));
}

/// The header: the column titles, a line between two of them, and the line under all.
function header(facts) {
  const id = STYLES.inset;
  const { height } = parts(facts, id).header;
  const line = facts.probe(id, "columnLine");
  const under = facts.probe(id, "headerLine");
  const lineColor = facts.color("tableHeaderLine", id, "headerLine", "color");
  const sidebarLine = facts.color("sidebarHeaderLine", STYLES["source-list"], "headerLine", "color");
  const room = columnRoom(facts);
  const divider = { position: "absolute", top: round(line.y), width: line.width, height: round(line.height), background: lineColor };
  const ofSidebar = [{ if: SIDEBAR, style: { background: sidebarLine } }];
  // A line between the rows' cells goes on to the end of the table, which cuts it off.
  const below = (name, only, side) => ({
    name,
    source: "measured",
    only: ["has:column-lines", ...only],
    style: { position: "absolute", top: height, width: 1, height: 4000, background: "$tableGrid", ...side },
    when: [{ if: SIDEBAR, style: { background: "$sidebarGrid" } }],
  });
  return {
    name: "header",
    source: "measured",
    only: ["slot:header"],
    style: { position: "relative", height },
    parts: [
      { name: "under", source: "measured", style: across({ bottom: 0, height: under.height, background: lineColor }), when: [...ofSidebar, headerLine(facts)] },
      {
        name: "columns",
        style: { height },
        when: [
          { if: EDGE, style: { paddingStart: measures(facts, id).side } },
          ...sharedEnd(measures(facts, id).side),
        ],
        parts: [
          {
            name: "column",
            repeat: "slot:header",
            style: { position: "relative", alignItems: "center", ...room.style },
            when: [...room.when, ...sharedWidth(facts)],
            parts: [
              { name: "title", when: [...outlineTitle(facts), ...titleEnd(facts, measures(facts, id))], slot: "item" },
              {
                name: "line",
                source: "measured",
                style: { ...divider, right: 0 },
                when: [...ofSidebar, noLastLine],
              },
              // Beside a highlighted first column AppKit draws the line before it too.
              { name: "line-before", source: "measured", only: [...EDGE, "first", "item:selected"], style: { ...divider, left: -1 }, when: ofSidebar },
              below("line-below", ["!last"], { right: 0 }),
              below("line-start", [...EDGE, "first"], { left: -1 }),
            ],
          },
        ],
      },
    ],
  };
}

/// What stands behind a row: every second one's band, and the chosen rows, which join.
function behind(facts) {
  const corner = bandCorner(facts);
  const side = measures(facts, STYLES.inset).side;
  const corners = { borderTopLeftRadius: corner, borderTopRightRadius: corner, borderBottomLeftRadius: corner, borderBottomRightRadius: corner };
  const join = facts.probe("table-chosen-two", "chosenLine");
  const place = { ...across({ top: 0, bottom: 0 }) };
  const inset = { left: side, right: side };
  const chosen = (token, id) => facts.color(token, id, "chosenFill");
  const line = (token, id) => facts.color(token, id, "chosenLine", "color");
  const list = "table.source-list-chosen";
  return [
    {
      name: "band",
      source: "measured",
      only: ["has:striped", "odd"],
      style: { ...place, background: facts.color("tableBand", "table-striped", "bandFill") },
      when: [{ if: EDGE, style: { ...inset, borderRadius: corner } }],
    },
    {
      name: "chosen",
      source: "measured",
      only: ["item:selected"],
      style: { ...place, background: "$unemphasizedSelectedContent" },
      when: [
        { if: ["focused"], style: { background: "$selectedContent" } },
        { if: SIDEBAR, style: { background: chosen("sidebarChosen", list) } },
        { if: [...SIDEBAR, "focused"], style: { background: chosen("sidebarChosenFocused", `${list}-focused`) } },
        { if: EDGE, style: { ...inset, ...corners } },
        { if: [...EDGE, "previous:selected"], style: { borderTopLeftRadius: 0, borderTopRightRadius: 0 } },
        { if: [...EDGE, "next:selected"], style: { borderBottomLeftRadius: 0, borderBottomRightRadius: 0 } },
      ],
    },
    {
      name: "joint",
      source: "measured",
      only: [...EDGE, "item:selected", "next:selected"],
      style: { position: "absolute", bottom: 0, left: join.x, right: join.x, height: join.height, background: line("tableJoint", "table-chosen-two") },
      when: [
        { if: ["focused"], style: { background: line("tableJointFocused", "table-chosen-two-focused") } },
        { if: SIDEBAR, style: { background: line("sidebarJoint", `${list}-two`) } },
        { if: [...SIDEBAR, "focused"], style: { background: line("sidebarJointFocused", `${list}-two-focused`) } },
      ],
    },
  ];
}

/// The line under a row, or under the place of one. An inset table has none under its last row.
function rowLine(facts, only) {
  const join = facts.probe("table-chosen-two", "chosenLine");
  return {
    name: "line",
    source: "measured",
    only: ["has:row-lines", ...only],
    style: across({ bottom: 0, height: 1, background: "$tableGrid" }),
    when: [
      { if: EDGE, style: { left: join.x, right: join.x } },
      { if: SIDEBAR, style: { background: "$sidebarGrid" } },
    ],
  };
}

/// The bands that go on where no row stands, down to the end of the view; `ends` rounds them off.
export function restBands(height, ends, place = [], lines = []) {
  const band = (only) => ({ name: "band", source: "measured", only: ["has:striped", ...only], style: { ...across({ top: 0, bottom: 0 }), background: "$tableBand" }, when: ends });
  return {
    style: { direction: "column", grow: 1, flexBasis: 0, minHeight: 0, overflow: "hidden" },
    parts: [{ name: "place", repeat: 40, style: { position: "relative", height }, when: place, parts: [band(["odd", "!odd:content"]), band(["!odd", "odd:content"]), ...lines] }],
  };
}

/// AppKit goes on with the bands and lines where no row stands, down to the end of the view.
function rest(facts) {
  const side = measures(facts, STYLES.inset).side;
  const bands = restBands(
    parts(facts, STYLES.inset).rowHeight,
    [{ if: EDGE, style: { left: side, right: side, borderRadius: bandCorner(facts) } }],
    [{ if: ["has:row-height"], style: { height: { times: "row-height" } } }],
    [rowLine(facts, [])],
  );
  return ["striped", "row-lines"].map((name) => ({
    name: `rest-${name}`,
    only: [`has:${name}`, ...(name === "striped" ? [] : ["!has:striped", "variant:plain|full-width"])],
    ...bands,
  }));
}

export function table(facts) {
  facts.color("tableGrid", "table.plain-grid", "gridRow", "color");
  facts.color("sidebarGrid", "table.source-list-grid", "gridRow", "color");
  const inset = measures(facts, STYLES.inset);
  const list = measures(facts, STYLES["source-list"]);
  return {
    source: "table",
    defaults: { "row-height": parts(facts, STYLES.inset).rowHeight, "per-level": perLevel(facts) },
    hands: ["variant", "size", "focused", "inactive", "number:column-lines", "number:row-height", "number:fitted-rows", "number:fills", "number:bordered", "number:outline", "number:tree", "number:per-level", "number:arrows-at-start"],
    plain: ["inset", "small", "medium", "large"],
    root: {
      name: "table",
      style: { direction: "column", width: "fill", background: "$textBackground", color: "$label", overflow: "hidden" },
      when: [{ if: SIDEBAR, style: { background: facts.color("sidebar", STYLES["source-list"], "view") } }, edge(facts)],
      parts: [
        header(facts),
        {
          name: "rows",
          source: "measured",
          style: { direction: "column", paddingTop: inset.above },
          when: [
            { if: ["variant:plain|full-width"], style: { paddingTop: 0 } },
            { if: SIDEBAR, style: { paddingTop: list.above } },
          ],
          parts: [
            {
              name: "row",
              repeat: "slot:content",
              style: { position: "relative", direction: "column" },
              parts: [...behind(facts), bareLine(facts), rowLine(facts, ["!last"]), rowLine(facts, ["last", "variant:plain|full-width"]), { name: "cells", style: { position: "relative", direction: "column" }, slot: "item" }],
            },
          ],
        },
        ...rest(facts),
      ],
    },
  };
}

/// The font size of the title of a group.
const GROUP_SIZE = 11;

/// A group row that floats stands at the edge of the rows, over the space that a table leaves before
/// the first one, and has a line of two halves over its whole width.
function floating(facts) {
  const id = "table-group-floats";
  const { header, rows } = parts(facts, id);
  const line = (name, token, bottom) => ({ name, source: "measured", only: ["has:floating"], style: { position: "absolute", left: 0, right: 0, bottom, height: 0.5, background: facts.color(token, id, token) } });
  return {
    when: [
      { if: ["has:floating"], style: { top: header.height - rows[0].y } },
      { if: ["has:floating", "variant:plain"], style: { top: 0 } },
    ],
    parts: [line("edge", "floatEdge", 0.5), line("edgeBelow", "floatEdgeBelow", 0)],
  };
}

/// One row: its cells at the columns' places, or the title of a group.
export function tableRow(facts) {
  const { rowHeight, font } = parts(facts, STYLES.inset);
  const room = columnRoom(facts);
  const side = measures(facts, STYLES.inset).side;
  const size = (name) => ({ if: [`size:${name}`], style: { fontSize: parts(facts, `table-${name}-rows`).font.pointSize } });
  const group = Object.entries(STYLES).map(([style, id]) => {
    const { rows, labels } = parts(facts, `${id}-group`);
    const { x } = labels.find((one) => one.text === "Alpha").frame;
    return { if: ["has:group", ...(style === "inset" ? [] : [`variant:${style}`])], style: { minHeight: rows[0].height, paddingStart: x } };
  });
  const float = floating(facts);
  const ink = (token, id) => facts.color(token, id, "chosenInk", "color");
  const list = "table.source-list-chosen";
  return {
    source: "row",
    hands: ["inactive", "number:in-row=1", "number:in-sidebar-row=1 if variant:source-list", "number:on-accent=1 if selected focused"],
    defaults: { "row-height": rowHeight, depth: 0, "per-level": perLevel(facts) },
    plain: ["inset", "medium"],
    root: {
      name: "row",
      source: "measured",
      style: { position: "relative", alignItems: "center", width: "fill", minHeight: rowHeight, color: "$label", fontSize: font.pointSize },
      when: [
        { if: EDGE, style: { paddingStart: side } },
        ...sharedEnd(side),
        { if: ["has:row-height"], style: { minHeight: { times: "row-height" } } },
        // As high as what the cells hold.
        { if: ["has:fitted-rows"], style: { minHeight: 0 } },
        size("small"),
        size("large"),
        { if: SIDEBAR, style: { color: facts.color("sidebarInk", "table.source-list", "rowInk", "color") } },
        // The texts of an outline there have the color of its icons.
        { if: OF_TREE, style: { color: facts.color("sidebarRowIcon", "table.source-list-outline-icons", "icon0") } },
        { if: ["selected", "focused"], style: { color: "$onAccent" } },
        { if: ["selected", "focused", "inactive"], style: { color: "$label" } },
        { if: [...SIDEBAR, "selected"], style: { color: ink("sidebarChosenInk", list) } },
        { if: [...SIDEBAR, "selected", "focused"], style: { color: ink("sidebarChosenInkFocused", `${list}-focused`) } },
        { if: [...OF_TREE, "selected", "focused"], style: { color: facts.color("sidebarChosenRowIcon", "table.source-list-outline-icons-chosen-focused", "icon0") } },
        ...group,
        { if: ["has:group"], style: { fontSize: GROUP_SIZE, fontWeight: 600, color: facts.color("tableGroup", "table-group", "groupInk", "color") } },
        { if: ["has:group", ...SIDEBAR], style: { color: facts.color("sidebarGroup", "table.source-list-group", "groupInk", "color") } },
        ...float.when,
      ],
      parts: [
        ...float.parts,
        // Its baseline is that of a cell in the font of the rows.
        { name: "title", only: ["has:group"], style: { whiteSpace: "nowrap", marginTop: Math.round(font.ascender) - GROUP_SIZE }, slot: "content" },
        {
          name: "cell",
          repeat: "slot:content",
          style: { position: "relative", alignItems: "center", alignSelf: "stretch", whiteSpace: "nowrap", ...room.style },
          when: [...room.when, ...sharedRoom(facts), ...sharedWidth(facts)],
          parts: [
            ...outlineArrows(facts),
            { name: "content", style: { alignItems: "center" }, when: outlineCell(facts), slot: "item" },
            {
              name: "line",
              source: "measured",
              only: ["has:column-lines", "!last"],
              style: { position: "absolute", right: 0, top: 0, bottom: 0, width: 1, background: "$tableGrid" },
              when: [{ if: SIDEBAR, style: { background: "$sidebarGrid" } }],
            },
          ],
        },
      ],
    },
  };
}

/// The title of a column, and the arrow of the one the rows are sorted by.
export function tableColumn(facts) {
  const font = parts(facts, STYLES.inset).titleFont;
  const cell = parts(facts, "table-ascending").cells[0];
  const header = parts(facts, "table-ascending").header;
  const { pad } = measures(facts, STYLES.inset);
  const arrows = Object.entries({ ascending: "up", descending: "down" }).map(([order, direction]) => {
    const mark = facts.probe(`table-${order}`, "sort");
    facts.glyph(`table-column-${order}`, chevron(mark, direction, "drawn"));
    return {
      name: "arrow",
      source: "measured",
      only: ["has:ascending", `is:ascending=${order === "ascending" ? 1 : 0}`],
      glyph: `table-column-${order}`,
      style: {
        position: "absolute",
        right: round(cell.x + pad + cell.width - mark.x - mark.width),
        top: round(mark.y - header.y),
        width: mark.width,
        height: mark.height,
        color: facts.color("sortArrow", `table-${order}`, "sort", "color"),
      },
    };
  });
  return {
    source: "table",
    open: [{ ...DRAWN("The arrow of the sorted column"), if: ["has:ascending"] }],
    root: {
      name: "column",
      source: "measured",
      style: { position: "relative", alignItems: "center", height: header.height, fontSize: font.pointSize, color: "$headerText" },
      // AppKit writes the title of the highlighted column semibold; the widths agree.
      when: [{ if: ["selected"], style: { fontWeight: 600 } }],
      parts: [text("label", "label"), text("content", "content"), ...arrows],
    },
  };
}
