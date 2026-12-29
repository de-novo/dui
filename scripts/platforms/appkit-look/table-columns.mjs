// The table of SwiftUI: AppKit's table view with columns that share the width (`fills`), and an
// edge around it where the application asks for one (`bordered`).
import { round } from "../../../target/look-tools/look-facts.cjs";

const FILLS = "has:fills";
const [PLAIN, BORDERED] = ["table-columns", "table.full-width-columns"];

const parts = (facts, id) => facts.case(id).parts;
/// The part of the width that a column gets: as much as every other one, unless the application
/// gives it a width (`kept`), and the side at which it has its texts (`at-end`, `at-middle`). Under an edge the first one is wider than the others.
export function sharedWidth(facts) {
  const { cells, columns } = parts(facts, BORDERED);
  const around = columns[0].width - cells[0].width;
  return [
    { if: [FILLS], style: { grow: 1, flexBasis: 0, minWidth: 0 } },
    { if: [FILLS, "current:kept"], style: { grow: 0, flexBasis: "auto" } },
    { if: [FILLS, "has:bordered", "first", "!current:kept"], style: { flexBasis: round(cells[0].width - cells[1].width + around) } },
    { if: ["current:at-end"], style: { justifyContent: "end" } },
    { if: ["current:at-middle"], style: { justifyContent: "center" } },
  ];
}

/// The columns take all of the table: as much room after them as before (`side`), and no line after
/// the last one.
export const sharedEnd = (side) => [
  { if: [FILLS], style: { width: "fill" } },
  { if: [FILLS, "!variant:plain|full-width"], style: { paddingEnd: side } },
];
export const noLastLine = { if: [FILLS, "last"], style: { display: "none" } };

/// The room that AppKit leaves after a title beyond that after the cells (`after` in the first
/// column, `end` in the last), for a title that stands at the end or in the middle.
export function titleEnd(facts, { after, end, pad }) {
  const { columns, labels } = parts(facts, PLAIN);
  const beyond = (at, room) => round(columns[at].x + columns[at].width - labels[at].frame.x - labels[at].frame.width + pad - room);
  return [
    { if: [FILLS], style: { marginEnd: beyond(0, after) } },
    { if: [FILLS, "last"], style: { marginEnd: beyond(1, end) } },
    { if: [FILLS, "current:kept"], style: { marginEnd: 0 } },
  ];
}

/// The room around the text of a cell, which SwiftUI places itself.
export function sharedRoom(facts) {
  const { columns, cells } = parts(facts, PLAIN);
  const before = (at) => cells[at].x - columns[at].x;
  const after = (at) => round(columns[at].width - before(at) - cells[at].width);
  return [
    { if: [FILLS], style: { paddingStart: before(1), paddingEnd: after(0) } },
    { if: [FILLS, "first"], style: { paddingStart: before(0) } },
    { if: [FILLS, "last"], style: { paddingEnd: after(1) } },
  ];
}

/// The line under the header, which stands over another one, and one under each row of a table
/// without bands. Under the rows that are not there stands none.
export const headerLine = (facts) => ({ if: [FILLS], style: { background: facts.color("tableColumnsHeaderLine", PLAIN, "headerLine", "color") } });
export function bareLine(facts) {
  const id = `${PLAIN}-unstriped`;
  const right = (name) => round(facts.frame(name).width - facts.probe(name, "rowLine").x - facts.probe(name, "rowLine").width);
  const framed = facts.probe(`${BORDERED}-unstriped`, "rowLine");
  const around = facts.probe(BORDERED, "edge").height;
  return {
    name: "line",
    source: "measured",
    only: [FILLS, "!has:striped"],
    style: { position: "absolute", bottom: 0, left: facts.probe(id, "rowLine").x, right: right(id), height: facts.probe(id, "rowLine").height, background: facts.color("tableColumnsLine", id, "rowLine", "color") },
    when: [{ if: ["variant:full-width"], style: { left: framed.x - around, right: right(`${BORDERED}-unstriped`) - around } }],
  };
}

/// The line around the table.
export const edge = (facts) => ({ if: ["has:bordered"], style: { border: facts.probe(BORDERED, "edge").height, borderColor: facts.color("tableEdge", BORDERED, "edge", "color") } });
