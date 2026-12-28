// A split view in the wide window of an iPad: a column on a panel of glass, a second one beside it,
// the page, and the button that hides or shows the first. The pictures of an iPad show the places and
// the colors. An iPhone shows one column alone, which the converter chooses.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { apartArrows } from "../shapes.mjs";
import { apart, film, placed } from "./shared.mjs";
import { bent } from "./sheets.mjs";
import { sidebarMark } from "./split.mjs";

const [BESIDE, OVER, HIDDEN, END, PLAIN] = ["columns", "columns-over", "columns-hidden", "columns-end", "columns-plain"];
const COVER = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };
const SHADOW = "0px 8px 32px 0px #00000017";
/// The width of the first column, and beside a second one; the width of the second one, and beside a
/// first one.
const [FIRST, NARROW] = [320, 280];
const [SECOND, BETWEEN] = [320, 267.5];
/// How far the panel stands from the sides of its column and from the bottom of the screen.
const [APART, BELOW] = [10, 15];
const CORNER = 21;
const IS_END = "has:end-sidebar";
const IS_PLAIN = "has:plain-sidebar";
const SHOWN = ["slot:pane", "!has:hiddenSidebar"];

/// The first column: a panel of glass, or bare and with a line toward the next one.
function pane(facts) {
  const color = (token, id, name) => apart(facts, token, id, name);
  const light = [0, 1].map((at) => `inset 0px 0px 0px ${(at + 1) / 2}px ${color(`columnRim${at}`, BESIDE, `rim.${at}`)}`).join(", ");
  return {
    name: "sidebar",
    only: SHOWN,
    style: {
      position: "relative", direction: "column", width: FIRST, shrink: 0, marginX: APART, marginBottom: BELOW, paddingStart: APART, ...bent(CORNER),
      background: color("columnGlass", BESIDE, "panel"), boxShadow: `${light}, ${SHADOW}`,
    },
    when: [
      { if: ["slot:supplementary"], style: { width: NARROW } },
      { if: [IS_END], style: { paddingStart: 0, paddingEnd: APART } },
      { if: ["has:no-button"], style: { paddingStart: 0, paddingEnd: 0 } },
      { if: ["has:over"], style: { position: "absolute", zIndex: 1, left: 0, top: 0, bottom: 0, background: color("columnGlassOver", OVER, "panel") } },
      { if: ["has:over", IS_END], style: { left: "auto", right: 0 } },
      { if: [IS_PLAIN], style: { marginX: 0, marginBottom: 0, paddingStart: 0, paddingEnd: 0, ...bent(0), background: "#00000000", boxShadow: "none" } },
    ],
    slot: "pane",
  };
}

/// The black over the page beside the first column, from its ground and its title.
const scrim = (facts) => film(facts, "columnScrim", [{ id: OVER, name: "page", under: ["#ffffff", "#000000"] }, { id: OVER, name: "title", under: ["#000000", "#ffffff"] }]);

/// The hairline at the start of the column after a bare one or a second one.
const line = (facts, name, only) => ({ name, only, style: { position: "relative", width: 0, shrink: 0 }, parts: [{ name: "line", style: { position: "absolute", left: 0, top: 0, bottom: 0, width: 0.5, background: apart(facts, "columnLine", PLAIN, "line") } }] });

/// The picture on the button of the first column, on a disc of glass where no panel is behind it.
function toggle(facts, surface) {
  const [inside, bare, alone, mirrored] = [BESIDE, PLAIN, HIDDEN, END].map((id) => facts.probe(id, "toggle"));
  const mark = placed(facts, "column-sidebar", alone, sidebarMark(alone), { x: APART, y: 0 });
  const disc = { position: "absolute", top: 0, width: surface.height, color: "$barButton", ...surface };
  const button = "!has:no-button";
  return [
    { name: "column-button", only: [...SHOWN, button, `!${IS_PLAIN}`], glyph: "column-sidebar", style: { position: "absolute", left: inside.x, top: inside.y, width: inside.width, height: inside.height, color: "$label" }, when: [
      { if: ["has:over"], style: { zIndex: 1 } },
      { if: ["slot:supplementary"], style: { left: round(inside.x - FIRST + NARROW) } },
      { if: [IS_END], style: { left: "auto", right: round(facts.frame(END).width - mirrored.x - mirrored.width), transform: { kind: "transforms", operations: [{ scale: { x: -1, y: 1 } }] } } },
    ] },
    { name: "column-disc", only: [...SHOWN, button, IS_PLAIN], style: { ...disc, left: round(bare.x - alone.x + APART) }, parts: [mark] },
    { name: "sidebar-button", only: ["has:hiddenSidebar", button], style: { ...disc, left: APART }, parts: [mark] },
  ];
}

/// The button at the start of the page that hides all the other columns.
function expand(facts, surface) {
  const box = { x: 11.5, y: 12, width: 20.5, height: 20.5 };
  return { name: "expand-button", only: ["has:expand-button"], style: { position: "absolute", left: APART, top: 0, width: surface.height, color: "$barButton", ...surface }, parts: [placed(facts, "column-expand", box, apartArrows(box, 2, "drawn"))] };
}

/// The look, from the pictures of the iPad (`facts`), the glass of the bars and the look of Catalyst.
export function wideColumns(facts, { surface }, catalyst) {
  const inspector = catalyst.root.parts.find(({ name }) => name === "inspector");
  return {
    source: "split",
    open: [
      { if: ["slot:pane"], what: "The blur of the glass behind the first column, and how a dark one lets the page through" },
      { if: ["slot:pane"], what: "The page of the application behind the panel of the first column, where iOS goes on with it" },
      { if: ["has:hiddenSidebar", IS_END], what: "The place of the button at the other side, which the pictures do not show" },
      { if: ["slot:pane", "slot:supplementary"], what: "The title of the second column, which iOS puts two and a half points further to the start beside the first" },
      { if: ["slot:trailing-pane"], what: "The inspector of an iPad: the look has the one of Mac Catalyst" },
      { if: ["slot:title"], what: "The title and the buttons of a page in a column of the older NavigationView" },
    ],
    root: {
      name: "view",
      source: "measured",
      style: { position: "relative", width: "fill", height: "fill", background: "$systemBackground" },
      when: [{ if: [IS_END], style: { direction: "row-reverse" } }],
      parts: [
        pane(facts),
        line(facts, "first-line", [...SHOWN, IS_PLAIN]),
        { name: "second", only: ["slot:supplementary"], style: { direction: "column", shrink: 0, width: BETWEEN }, when: [{ if: ["has:hiddenSidebar"], style: { width: SECOND } }], slot: "supplementary" },
        line(facts, "second-line", ["slot:supplementary"]),
        { name: "content", style: { position: "relative", direction: "column", grow: 1, shrink: 1 }, parts: [{ name: "page", style: { direction: "column", grow: 1 }, slot: "content" }, expand(facts, surface)] },
        { ...inspector, source: "catalyst" },
        { name: "scrim", only: [...SHOWN, "has:over"], style: { ...COVER, background: scrim(facts) } },
        ...toggle(facts, surface),
      ],
    },
  };
}
