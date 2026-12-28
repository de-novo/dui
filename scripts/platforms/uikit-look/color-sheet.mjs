// The panel of colors (UIColorPickerViewController) with its grid. The pictures give the colors of
// the grid and the places; the pipette is our own drawing.
import { FULL, layers, line, percent } from "../appkit-look/colors.mjs";
import { DRAWN } from "../appkit-look/marks.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { cross, plus } from "../shapes.mjs";
import { CELLS } from "../ios-panels-places.mjs";
import { placed } from "./shared.mjs";
import { bent, wide } from "./sheets.mjs";

const ID = "color-picker";
const OPAQUE = "has:opaque";
/// iOS sets the rows on whole pixels, so they are 31 and 30.67 points high in turn.
const ROW = [31, 30.67];
const GRID = { height: 308.33, columns: 12 };
/// The row of the opacity, which a panel without it leaves out.
const OPACITY = 78.67;
/// The squares under the opacity, and a knob that stands on them at both ends.
const SQUARE = 12;
const TRACK = { height: 34, knob: 34.67 };
const CHOSEN = "$pickedColor";
/// The color of the panel's words.
const ink = (facts) => facts.color("pickedInk", ID, "words.title", "color");
/// The colors that iOS offers beside the chosen one until the user adds others.
const OFFERED = 5;

/// A row of the grid as one layer with a hard edge between its colors.
function gridRow(facts, row) {
  const colors = Array.from({ length: GRID.columns }, (_, column) => facts.probe(ID, `cell.${row}.${column}`));
  const share = 100 / colors.length;
  const stops = colors.map((color, at) => ({ color, start: percent(round(at * share)), end: percent(round((at + 1) * share)) }));
  return { name: "row", source: "measured", style: { height: ROW[row % 2], shrink: 0, fillLayers: layers({ kind: "linearGradient", angle: 90, stops }) } };
}

/// The colors, and the ring around the one that a new panel starts with.
function grid(facts) {
  const ring = facts.color("pickedCell", ID, "cellRing");
  return {
    name: "grid",
    source: "measured",
    style: { position: "relative", height: GRID.height, marginStart: 16, marginEnd: 14, marginTop: 15, shrink: 0 },
    parts: [
      { name: "cells", style: { ...FULL, direction: "column", overflow: "hidden", ...bent(8.5) }, parts: Array.from({ length: CELLS.rows }, (_, row) => gridRow(facts, row)) },
      {
        name: "ring",
        source: "measured",
        only: ["!accent:any"],
        style: { position: "absolute", right: -1.3, top: -1.3, width: 33.6, height: 34, border: 2.6, borderColor: ring, borderRadius: 2, borderTopRightRadius: 9.5, boxShadow: "0px 0px 8px 0px #00000017" },
      },
    ],
  };
}

/// Every other square of a board, as wide as a panel may be; the track cuts it.
function board() {
  const columns = 80;
  const squares = Array.from({ length: Math.ceil(TRACK.height / SQUARE) }, (_, row) => Array.from({ length: columns / 2 }, (_, at) => `M${(2 * at + (row % 2)) * SQUARE} ${row * SQUARE}h${SQUARE}v${SQUARE}h-${SQUARE}Z`));
  return { viewBox: `0 0 ${columns * SQUARE} ${3 * SQUARE}`, d: squares.flat().join(""), source: "drawn" };
}

function opacity(facts) {
  const wide = 124;
  facts.glyph("color-board", board());
  return {
    name: "opacity",
    source: "measured",
    only: [`!${OPAQUE}`],
    style: { position: "relative", height: OPACITY, shrink: 0 },
    parts: [
      { name: "heading", text: "OPACITY", style: { position: "absolute", left: 16, top: 16.2, fontSize: 13, lineHeight: 18, fontWeight: 600, letterSpacing: 0, whiteSpace: "nowrap", color: facts.color("pickedHeading", ID, "words.heading", "color") } },
      {
        name: "track",
        style: { position: "absolute", left: 16, right: wide - 16, top: 39.67, height: TRACK.height },
        parts: [
          {
            name: "board",
            style: { ...FULL, overflow: "hidden", borderRadius: TRACK.height / 2 },
            parts: [
              { name: "squares", glyph: "color-board", style: { position: "absolute", left: 0, top: 0, width: 80 * SQUARE, height: 3 * SQUARE, color: facts.color("pickedBoard", ID, "square") } },
              { name: "fade", style: { ...FULL, fillLayers: layers(line(90, `${CHOSEN}/opaque/0`, `${CHOSEN}/opaque`)) } },
            ],
          },
          { name: "knob", style: { position: "absolute", left: { times: "opacity", percent: 100, dp: -TRACK.height, plus: (TRACK.height - TRACK.knob) / 2 }, top: (TRACK.height - TRACK.knob) / 2, width: TRACK.knob, height: TRACK.knob, borderRadius: TRACK.knob / 2, border: 3, borderColor: "#ffffff" } },
        ],
      },
      { name: "field", text: "{opacity}%", style: { position: "absolute", right: 16, top: 38.67, width: 76, height: 36, ...bent(9.4), alignItems: "center", justifyContent: "center", fontSize: 17, lineHeight: "normal", fontWeight: 500, letterSpacing: 0, whiteSpace: "nowrap", color: ink(facts), background: facts.color("pickedField", ID, "field") } },
    ],
  };
}

/// The chosen color, over black and over white where it lets something through, and the others.
function kept(facts) {
  const under = (color) => `${CHOSEN} over ${color}`;
  const half = { kind: "linearGradient", angle: 135, stops: [{ color: under("#000000"), start: percent(0), end: percent(50) }, { color: under("#ffffff"), start: percent(50), end: percent(100) }] };
  const dot = { position: "absolute", top: 0, width: 30, height: 30, borderRadius: 15 };
  const at = (index) => 113 + 48 * index;
  const sign = facts.probe(ID, "plus");
  return {
    name: "kept",
    source: "measured",
    style: { position: "relative", height: 78, marginTop: 22, shrink: 0 },
    parts: [
      { name: "chosen", style: { position: "absolute", left: 16, top: 0, width: 78, height: 78, ...bent(10.5), fillLayers: layers(half) } },
      ...Array.from({ length: OFFERED }, (_, index) => ({ name: "offered", style: { ...dot, left: at(index), background: facts.probe(ID, `offered.${index}`) } })),
      { name: "add", style: { ...dot, left: at(OFFERED), background: facts.color("pickedAdd", ID, "add"), color: facts.color("pickedPlus", ID, "plus", "color") }, parts: [placed(facts, "color-plus", sign, plus(sign, "drawn"), { x: at(OFFERED), y: 529.33 })] },
    ],
  };
}

function header(facts) {
  const sign = facts.probe(ID, "cross");
  const pipette = facts.probe(ID, "pipette");
  // A bulb, its neck, a collar across it, and the tube below them with a hole.
  facts.glyph("color-pipette", { viewBox: "0 0 23.33 23", source: "drawn", d: [
    "M19.37 0A3.96 3.96 0 0 1 19.37 7.92A3.96 3.96 0 0 1 19.37 0Z",
    "M15.5 2.5L21 7.5C19.5 8.3 18.3 8.4 17.5 9.4L13.96 5.75C15 5 14.9 3.9 15.5 2.5Z",
    "M13.65 5.54L17.61 9.83A1.67 1.67 0 0 1 15.15 12.09L11.19 7.8A1.67 1.67 0 0 1 13.65 5.54Z",
    "M11.9 8.1L15 11.3L6.04 20.42C4.6 21.8 3 21.9 2.2 22.4L1.25 22.9L0 21.67L.6 20.8C1.2 20 1.1 19.1 2.5 17.7Z",
    "M12.7 9.58L3.5 18.8A.9 .9 0 0 0 4.7 20L13.75 10.63Z",
  ].join("") });
  return {
    name: "header",
    source: "measured",
    style: { position: "relative", height: 55, shrink: 0 },
    parts: [
      { name: "pipette", glyph: "color-pipette", style: { position: "absolute", left: pipette.x, top: pipette.y, width: pipette.width, height: pipette.height, color: "$tint" } },
      { name: "title", text: "Colors", style: { position: "absolute", left: 178.4, top: 16.7, fontSize: 17, lineHeight: 22, fontWeight: 600, letterSpacing: 0, whiteSpace: "nowrap", color: ink(facts) } },
      placed(facts, "color-cross-sign", sign, cross(sign, "drawn")),
    ],
  };
}

/// The names of the three ways to choose a color; the pictures hold the grid.
function ways(facts) {
  const chosen = { background: facts.color("pickedWay", ID, "way"), borderRadius: 14 };
  return {
    name: "ways",
    source: "measured",
    style: { height: 32, marginX: 16, padding: 2, gap: 4.5, borderRadius: 16, shrink: 0, background: facts.color("pickedWays", ID, "ways") },
    parts: ["Grid", "Spectrum", "Sliders"].map((text, at) => ({ name: "way", text, style: { grow: 1, shrink: 1, flexBasis: 0, height: "fill", alignItems: "center", justifyContent: "center", fontSize: 13, fontWeight: at ? 400 : 500, letterSpacing: 0, whiteSpace: "nowrap", color: ink(facts), ...(at ? { paddingEnd: 1 } : chosen) } })),
  };
}

export function colorSheet(facts) {
  facts.add("pickedColor", { light: "#000000", dark: "#000000", author: "accentColor", source: "measured" });
  return {
    source: "colorSheet",
    defaults: { opacity: 1 },
    open: [
      { if: ["accent:any"], what: "The ring around the place of the grid that has exactly the color of the application" },
      { what: "The colors that the user keeps in the panel, and the spectrum and the sliders behind its other two buttons" },
      DRAWN("The pipette"),
    ],
    root: {
      name: "panel",
      source: "measured",
      style: { ...wide(802), background: facts.color("pickedSheet", ID, "sheet") },
      parts: [header(facts), ways(facts), grid(facts), opacity(facts), { name: "line", source: "measured", style: { height: 0.33, marginX: 16, marginTop: 18, shrink: 0, background: facts.color("pickedLine", ID, "line") } }, kept(facts)],
    },
  };
}
