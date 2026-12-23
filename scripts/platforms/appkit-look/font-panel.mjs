// The font panel before a font is chosen: a sheet of glass for the families, the tools over the
// page, and what the app adds under the page.
import { panelLine, toolLights } from "./color-panel.mjs";
import { DRAWN } from "./marks.mjs";
import { castShadow } from "./paint.mjs";
import { CELL } from "./rounding.mjs";
import { sidebarGlass } from "./splits.mjs";

const PLAIN = "font-picker";
/// The bar of the tools, the sheet under it, and the page beside the sheet.
const [BAR, SHEET] = [38, { inset: 8, width: 235 }];
const PAGE = SHEET.inset + SHEET.width;

/// The two items of the bar, each on its own capsule of glass.
function tools(facts) {
  const color = (token, probe, field) => facts.color(token, PLAIN, probe, field);
  const [height, top] = [22, 8];
  const capsule = {
    position: "absolute", top, height, borderRadius: height / 2, alignItems: "center", whiteSpace: "nowrap", background: color("fontToolFill", "pill"),
    boxShadow: castShadow(facts, PLAIN, { top, bottom: top + height }),
  };
  const when = [{ if: ["inactive"], style: { boxShadow: "none" } }];
  const rim = { name: "rim", source: "measured", style: { inset: 0, border: 0.5, borderColor: color("fontToolRim", "pillRim"), borderRadius: height / 2 } };
  // A ring, and a handle a quarter thicker than it, from two lines.
  facts.glyph("font-magnifier", { viewBox: "0 0 11 11", d: "M4.3 .85A3.8 3.8 0 1 1 4.3 8.45A3.8 3.8 0 1 1 4.3 .85ZM7.05 7.65L9.6 10.2M7.3 7.4L9.85 9.95", source: "drawn", stroke: 1.15 });
  const search = 303;
  return [
    { name: "sizes", source: "measured", style: { ...capsule, ...CELL, left: 263.5, width: 27.5, justifyContent: "center", fontSize: 11, fontWeight: 300, letterSpacing: 0.4, paddingStart: 0.4, lineHeight: 14, color: color("fontToolInk", "sizes", "color") }, when, parts: [rim, { name: "letters", text: "Aa" }] },
    {
      name: "search",
      source: "measured",
      style: { ...capsule, left: search, right: 8, alignItems: "start", paddingStart: 18, paddingTop: 2, fontSize: 13, fontWeight: 500, lineHeight: 16, color: color("fontSearchInk", "words", "color") },
      when,
      parts: [
        rim,
        { name: "magnifier", source: "measured", glyph: "font-magnifier", style: { position: "absolute", left: 5, top: 5, square: 11, color: color("fontSearchMark", "magnifier", "color") } },
        { name: "words", text: "Search" },
      ],
    },
  ];
}

export function fontPanel(facts) {
  const { width, height } = facts.frame(PLAIN);
  const glass = sidebarGlass(facts, castShadow(facts, PLAIN, { top: BAR, bottom: height - SHEET.inset }, "sheet"));
  return {
    source: "fontPanel",
    open: [
      { what: "The families of the machine, which AppKit puts into its list only on a screen, and the typefaces of a chosen one" },
      { what: "The glass of the list and of the tools: the content behind it that shows through" },
      DRAWN("The magnifier"),
      { what: "The letters of the button beside the search field, which AppKit has as a picture" },
    ],
    root: {
      name: "panel",
      source: "measured",
      style: { position: "relative", direction: "column", alignItems: "stretch", width, height, paddingStart: PAGE },
      when: [{ if: ["slot:accessory"], style: { width: facts.frame(`${PLAIN}-accessory`).width } }],
      parts: [
        {
          name: "page",
          style: { grow: 1, height: 0, paddingStart: 4, alignItems: "center", justifyContent: "center", color: "$tertiaryLabel", fontSize: 13, lineHeight: 16, whiteSpace: "nowrap" },
          text: "Please select a font.",
        },
        { ...panelLine(facts), only: ["slot:accessory"] },
        { name: "accessory", only: ["slot:accessory"], style: { shrink: 0, direction: "column", alignItems: "stretch" }, slot: "accessory" },
        { name: "sheet", source: "measured", style: { position: "absolute", left: SHEET.inset, top: BAR, bottom: SHEET.inset, width: SHEET.width, ...glass.style }, when: glass.when },
        toolLights(facts, 12, 14),
        ...tools(facts),
      ],
    },
  };
}
