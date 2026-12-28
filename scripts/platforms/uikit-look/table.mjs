// A SwiftUI Table as wide as an iPad's: a header, rows with a line under each, a capsule behind
// a chosen row, and arrows for a sorted column and for a row that holds others. SwiftUI answers
// nothing about its texts, so the host matches their ink with system fonts. It sets them as the
// Mac does, without the space UIKit adds between letters.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { chevron, sideChevron } from "../shapes.mjs";
import { tinted, WEIGHTS } from "./shared.mjs";

const [FIRST, SECOND] = ["cell.1", "cell.2"];
/// Where a text starts: its ink without the space the font leaves before it.
const start = ({ x, bearing }) => round(x - bearing);

export const table = () => ({
  source: "table",
  hands: ["before-chosen"],
  open: [
    { what: "A table in a compact width, which shows its first column alone" },
  ],
  root: { name: "table", source: "measured", style: { direction: "column", width: "fill" }, parts: [{ name: "rows", style: { direction: "column", width: "fill" }, slot: "content" }] },
});

export function tableRow(facts) {
  const at = (name, id = "table") => facts.probe(id, name);
  const [line, one, two, title] = [at("line"), at(FIRST), at(SECOND), at("header.1")];
  const { width } = facts.frame("table");
  const row = at("next.line").y - line.y;
  const header = round(line.y + line.height - row);
  const across = line.width;
  // Two columns of the same width with a space between them.
  const gap = round(2 * (start(two) - line.x) - across);
  // The titles stand closer to each other, each with some room at both ends of its own column.
  const inset = round(start(title) - start(one));
  const atEnd = at("header.2", "table.end");
  const insetEnd = round(line.x + across - atEnd.x - atEnd.width);
  const titleGap = Math.round(2 * (start(two) - inset - line.x) - across);
  // A column that the application gives a width is wider by the space it lacks in the header.
  const kept = [
    { if: ["current:kept"], style: { grow: 0, flexBasis: "auto" } },
    { if: ["current:at-end"], style: { justifyContent: "end" } },
    { if: ["current:at-middle"], style: { justifyContent: "center" } },
  ];
  const selected = at("selected", "table.selected");
  const child = round(start(at("next.1", "table.expanded")) - start(one));
  const color = (token, name, id = "table") => facts.color(token, id, name, "color");
  const mark = (name, id, probe, shape) => {
    const found = at(probe, id);
    facts.glyph(name, shape(found));
    return { glyph: name, style: { width: found.width, height: found.height } };
  };
  const arrow = (name, id, direction) => {
    const { glyph, style } = mark(`table-${name}`, id, "sort", (found) => chevron(found, direction, "drawn"));
    const words = title.x + title.width;
    return { name, only: ["variant:header", `current:${name}`], glyph, style: { ...style, marginStart: round(at("sort", id).x - words - insetEnd), color: tinted(facts, "tableHeading", "table", "header.1", "color") } };
  };
  const [closed, opened] = [at("disclosure", "table.children"), at("disclosure", "table.expanded")];
  const disclosure = (name, id, only, found, shape) => {
    const { glyph, style } = mark(`table-${name}`, id, "disclosure", shape);
    return { name, only: ["has:children", only], glyph, style: { ...style, position: "absolute", right: round(width - found.x - found.width), top: round(found.y - header), color: color("tableDisclosure", "disclosure", id) } };
  };
  return {
    source: "table",
    defaults: { depth: 0 },
    open: [
      { what: "The arrows are our own drawing from plain geometry at the measured box and stroke" },
    ],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", width: "fill", height: row, paddingX: line.x, gap, fontSize: one.fontSize, letterSpacing: 0 },
      when: [{ if: ["variant:header"], style: { height: header, gap: titleGap, fontSize: title.fontSize, letterSpacing: 0, fontWeight: WEIGHTS[title.weight], color: tinted(facts, "tableHeading", "table", "header.1", "color") } }],
      parts: [
        {
          name: "selection",
          only: ["selected"],
          style: { position: "absolute", top: 0, bottom: 0, left: selected.x, right: selected.x, borderRadius: row / 2, background: color("tableSelected", "selected", "table.selected") },
        },
        {
          name: "line",
          only: ["!variant:header", "!selected", "!has:before-chosen"],
          style: { position: "absolute", left: { times: "depth", dp: child, plus: line.x }, right: line.x, bottom: 0, height: line.height, background: facts.color("tableLine", "table", "line.color") },
        },
        {
          name: "cell",
          repeat: "slot:content",
          style: { position: "relative", grow: 1, shrink: 1, flexBasis: 0, minWidth: 0, alignItems: "center", whiteSpace: "nowrap" },
          when: [
            { if: ["!variant:header"], style: { color: color("tableText", SECOND) } },
            { if: ["!variant:header", "selected"], style: { color: color("tableChosenText", "words.1.1", "table.selected") } },
            { if: ["!variant:header", "first"], style: { color: color("tableTitle", FIRST) } },
            ...kept,
          ],
          parts: [
            {
              name: "text",
              slot: "item",
              when: [
                { if: ["!variant:header", "first"], style: { marginStart: { times: "depth", dp: child } } },
                { if: ["variant:header"], style: { marginStart: inset, marginEnd: insetEnd } },
                { if: ["variant:header", "current:kept"], style: { marginEnd: round(gap - titleGap - inset) } },
              ],
            },
            arrow("ascending", "table.ascending", "up"),
            arrow("descending", "table.descending", "down"),
          ],
        },
        disclosure("closed", "table.children", "!expanded", closed, (found) => sideChevron(found, "right", "drawn")),
        disclosure("opened", "table.expanded", "expanded", opened, (found) => chevron(found, "down", "drawn")),
      ],
    },
  };
}
