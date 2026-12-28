// The panel that opens files (UIDocumentPickerViewController), a sheet, and the screen on which an
// application of documents shows its files (UIDocumentBrowserViewController).
import { DRAWN } from "../appkit-look/marks.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { cross, magnifier, plus } from "../shapes.mjs";
import { FILES_OPEN, filesPage } from "./files-page.mjs";
import { apart, placed } from "./shared.mjs";
import { bent, floats, wide, words } from "./sheets.mjs";

const [PANEL, BROWSER] = ["file-picker", "file-browser"];
const IS_BROWSER = "variant:browser";
const HIGH = 44;
/// A button of a capsule is as wide as this, and the first and the last end this far from the ends.
const [CELL, END] = [53.33, -4];
/// The items of the application stand as far apart as in a navigation bar.
const BETWEEN = 12;

/// Three dots in a row.
function dots({ width, height }) {
  const radius = height / 2;
  const dot = (at) => `M${round(at)} ${round(radius)}a${round(radius)} ${round(radius)} 0 1 1 ${round(height)} 0a${round(radius)} ${round(radius)} 0 1 1 ${round(-height)} 0Z`;
  return { viewBox: `0 0 ${round(width)} ${round(height)}`, d: [0, (width - height) / 2, width - height].map(dot).join(""), source: "drawn" };
}
export const more = (facts, id = PANEL) => {
  const mark = facts.probe(id, "more");
  if (!facts.glyphs["files-more"]) facts.glyph("files-more", dots(facts.probe(PANEL, "more")));
  return { name: "more", glyph: "files-more", style: { width: mark.width, height: mark.height, shrink: 0 } };
};

const capsule = (facts, name, side, top, parts, extra = {}) => ({
  name,
  source: "measured",
  style: { position: "absolute", [side]: 16, top, height: HIGH, minWidth: HIGH, ...bent(HIGH / 2), background: "$filesTools", boxShadow: floats("14"), color: "$filesMark", alignItems: "center", ...extra },
  parts,
});
const cell = (parts, more = {}) => ({ name: "tool", style: { width: CELL, height: "fill", shrink: 0, alignItems: "center", justifyContent: "center", ...more }, parts });

/// The buttons at the end of the upper line: those of the application come first.
function tools(facts, top, id, name, draw) {
  const mark = facts.probe(id, name);
  if (!facts.glyphs[`files-${name}`]) facts.glyph(`files-${name}`, draw(mark, "drawn"));
  const sign = { name, glyph: `files-${name}`, style: { width: mark.width, height: mark.height, shrink: 0 } };
  return capsule(facts, "tools", "right", top, [
    { name: "tool", repeat: "slot:trailing", style: { minWidth: CELL, height: "fill", shrink: 0, alignItems: "center", justifyContent: "center" }, slot: "item" },
    cell([sign]),
    cell([more(facts)]),
  ], { paddingX: END });
}

function field(facts, top, id, fill) {
  const glass = facts.probe(PANEL, "magnifier");
  return {
    name: "search",
    source: "measured",
    style: { position: "absolute", left: 16, right: 16, top, height: HIGH, ...bent(HIGH / 2), background: fill, ...(id === PANEL ? { boxShadow: floats("10") } : {}), alignItems: "center", color: "$filesTitle" },
    parts: [
      placed(facts, "files-magnifier", glass, magnifier(glass, "drawn"), { x: 16, y: 71 }),
      { name: "prompt", text: "Search", style: words({ letterSpacing: 0.2, marginStart: 39.8, marginTop: 0.33, color: facts.color(`${id === PANEL ? "files" : "browser"}Prompt`, id, "words.search", "color") }) },
    ],
  };
}

export function filePanel(facts) {
  const color = (...probe) => apart(facts, ...probe);
  color("filesTitle", PANEL, "words.title", "color");
  color("filesMark", PANEL, "more", "color");
  color("filesTools", PANEL, "tools");
  const title = (shown, style, only) => ({ name: "title", ...shown, source: "measured", style: { ...words(style), position: "absolute" }, ...(only ? { only: [only] } : {}) });
  const large = { fontSize: 34, lineHeight: 41, fontWeight: 700, left: 16, top: 57 };
  return {
    source: "filePanel",
    open: [
      FILES_OPEN,
      { if: [IS_BROWSER, "!slot:title"], what: "The name of the application, which iOS writes before the title" },
      DRAWN("Every mark"),
      { if: ["slot:leading"], what: "Several buttons at the start of the screen of files, which would share their glass; one is measured" },
      { what: "The glass material: its blur and its shadow; one measured fill is drawn" },
    ],
    root: {
      name: "panel",
      source: "measured",
      style: { ...wide(facts.frame(PANEL).height, { goesOn: true }), background: color("filesSheet", PANEL, "sheet"), color: "$filesTitle" },
      when: [{ if: [IS_BROWSER], style: { height: facts.frame(BROWSER).height, background: color("browserPage", BROWSER, "page"), borderTopLeftRadius: 0, borderTopRightRadius: 0 } }],
      parts: [
        {
          name: "picker",
          only: [`!${IS_BROWSER}`],
          style: { position: "absolute", inset: 0 },
          parts: [
            title({ text: "Recents" }, { fontWeight: 600, left: 60, right: 60, top: 27.5, justifyContent: "center" }),
            tools(facts, 16, PANEL, "cross", cross),
            field(facts, 71, PANEL, "$filesTools"),
            ...filesPage(facts, { id: PANEL, prefix: "files", at: { top: 369.33 } }),
          ],
        },
        {
          name: "browser",
          only: [IS_BROWSER],
          style: { position: "absolute", inset: 0 },
          parts: [
            title({ slot: "title" }, large, "slot:title"),
            title({ text: "Recents" }, large, "!slot:title"),
            { name: "leading", only: ["slot:leading"], style: { position: "absolute", left: 16, top: 0, height: HIGH, gap: BETWEEN, alignItems: "center", color: "$filesMark" }, slot: "leading" },
            tools(facts, 0, BROWSER, "plus", plus),
            field(facts, 107, BROWSER, color("browserField", BROWSER, "field")),
            ...filesPage(facts, { id: BROWSER, prefix: "browser", at: { top: 392.33 } }),
          ],
        },
      ],
    },
  };
}
