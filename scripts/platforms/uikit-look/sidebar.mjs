// The sidebar in which an iPad shows the tabs of a tab bar controller: a sheet of glass that
// floats at the start of the screen, with a row for each tab, a heading over each group, and
// the application's header, footer and bar. The places are the labels' answers; the glass, the
// chosen row and the arrow come from the host's pictures.
import { chevron, round, uikitWeight, cornerAt, uikitFont as font, uikitGlass as glassEdge, uikitLabel as label, uikitPair as pair, uikitText as text, uikitTinted as tinted, uikitOpen as unmeasured } from "../../../target/look-tools/look-facts.cjs";

const [SIDEBAR, VIEWS] = ["tab-sidebar", "tab-sidebar.centered"];
const centre = ({ y, height }) => y + height / 2;
const end = ({ x, width }) => x + width;
const at = (facts, words) => label(facts, SIDEBAR, words).frame;

/// The sheet and its rows. The bar at the bottom, which UIKit makes as wide as the sheet, says
/// where the sheet is; the middles of the texts say how high a row is.
function sizes(facts) {
  const { height } = facts.frame(SIDEBAR);
  const bar = at(facts, "Bottom");
  const row = round(centre(at(facts, "Two")) - centre(at(facts, "One")));
  const chosen = facts.probe(SIDEBAR, "selected");
  const inset = round(end(bar) - end(chosen));
  const top = round(height - bar.y - bar.height);
  return { sheet: { x: bar.x, top, width: bar.width }, row, inset, above: round(centre(at(facts, "Header")) - row / 2 - top), start: round(at(facts, "Header").x - bar.x - inset) };
}

/// The space over and under a view of the application that stands as the header: SwiftUI gives it
/// that instead of the height of a row.
function around(facts, { sheet, row, above }) {
  const first = centre(label(facts, VIEWS, "One").frame) - row / 2;
  return round((first - sheet.top - above - at(facts, "Header").height) / 2);
}

export function tabSidebar(facts) {
  const { sheet, inset, above } = sizes(facts);
  const corner = facts.probe(SIDEBAR, "corner", "dark");
  const glass = { light: facts.probe(SIDEBAR, "glass").color, dark: facts.probe(SIDEBAR, "glass", "dark").color };
  const words = facts.probe(VIEWS, "words.bottom");
  const rows = { direction: "column", marginStart: inset, marginEnd: inset };
  return {
    source: "tabs",
    open: [
      { what: "The glass material: its blur; one measured fill is drawn, with the light along its edge" },
      { what: "The sizes an iPad gives the sheet and its rows; Mac Catalyst draws the rows as high as a Mac's" },
    ],
    root: {
      name: "sidebar",
      source: "catalyst",
      style: { width: round(sheet.x + sheet.width), height: "100%", paddingStart: sheet.x, paddingY: sheet.top },
      parts: [
        {
          name: "sheet",
          style: { position: "relative", direction: "column", grow: 1, minWidth: 0, paddingTop: above, borderRadius: cornerAt(round(corner.x - sheet.x), round(corner.at.y - sheet.top)), ...glassEdge(facts, "tabSidebarLight", pair(facts, SIDEBAR, "edge"), glass), background: facts.color("tabSidebarFill", SIDEBAR, "glass", "color") },
          parts: [
            { name: "header", style: rows, slot: "header" },
            { name: "rows", style: rows, slot: "content" },
            { name: "footer", style: rows, slot: "footer" },
            { name: "bottom-bar", style: { position: "absolute", left: 0, right: 0, bottom: 0, lineHeight: at(facts, "Bottom").height }, when: [{ if: ["variant:centered"], style: { justifyContent: "center", fontSize: words.fontSize, fontWeight: uikitWeight(words.weight), color: facts.color("tabSidebarView", VIEWS, "words.bottom", "color") } }], slot: "bottom-bar" },
          ],
        },
      ],
    },
  };
}

export function tabSidebarItem(facts) {
  const { sheet, inset, row, start, above } = sizes(facts);
  const [one, two, group] = ["One", "Two", "Group"].map((words) => label(facts, SIDEBAR, words));
  const [icon] = facts.case(SIDEBAR).parts.pictures;
  const edge = round(end(sheet) - inset);
  const corner = facts.probe(SIDEBAR, "selectedCorner");
  const arrow = facts.probe(SIDEBAR, "arrow");
  facts.glyph("sidebarArrow", chevron(arrow, "down", "drawn"));
  const color = (token, name) => facts.color(token, SIDEBAR, name, "color");
  const gap = (from, to) => round(centre(at(facts, to)) - centre(at(facts, from)) - row);
  const badge = label(facts, SIDEBAR, "3");
  return {
    source: "tabs",
    open: [
      { if: ["slot:icon"], what: "The wider space around a symbol; a picture at its own size is measured" },
      { if: ["variant:section", "!expanded"], what: "The arrow of a closed group, which the UIKit host has not measured" },
      unmeasured("A tab that is off", "disabled"),
    ],
    root: {
      name: "row",
      source: "catalyst",
      style: { alignItems: "center", width: "fill", minHeight: row, paddingStart: start, whiteSpace: "nowrap", ...font(two), color: color("tabSidebarText", "ink.Two") },
      when: [
        { if: ["selected"], style: { borderRadius: cornerAt(round(corner.x - sheet.x - inset), round(corner.at.y - centre(one.frame) + row / 2)), background: color("tabSidebarSelected", "selected"), color: tinted(facts, "tabSidebarChosen", SIDEBAR, "ink.One", "color") } },
        { if: ["variant:header", "slot:content"], style: { minHeight: 0, paddingY: around(facts, { sheet, row, above }), lineHeight: at(facts, "Header").height, color: facts.color("tabSidebarView", VIEWS, "words.header", "color") } },
        { if: ["variant:section"], style: { ...font(group), color: color("tabSidebarGroup", "ink.Group"), marginTop: gap("Two", "Group"), marginBottom: gap("Group", "Three") } },
      ],
      parts: [
        { name: "icon", style: { marginEnd: round(one.frame.x - end(icon)), color: facts.color("tabSidebarIcon", SIDEBAR, "icon.Two") }, when: [{ if: ["selected"], style: { color: tinted(facts, "tabSidebarChosenIcon", SIDEBAR, "icon.One") } }], slot: "icon" },
        text("label", "label", { grow: 1, shrink: 1, minWidth: 0 }),
        text("content", "content"),
        text("badge", "badge", { ...font(badge), color: color("tabSidebarBadge", "ink.3"), marginEnd: round(edge - end(badge.frame)) }),
        { name: "trailing", slot: "trailing" },
        { name: "arrow", only: ["variant:section", "expanded"], glyph: "sidebarArrow", style: { width: arrow.width, height: arrow.height, marginEnd: round(edge - end(arrow)), color: color("tabSidebarArrow", "arrow") } },
      ],
    },
  };
}
