// The sidebar of a tab view that adapts: a sheet of glass with a row for each tab, a heading
// over the tabs of a section, and what an app puts over, under and below the rows.
import { corner, sidebarGlass } from "./splits.mjs";

const PLAIN = "page-sidebar";
const AROUND = "page-sidebar-around";
/// The column of the icons, which stand in its middle, and the room up to the title.
const ICONS = { width: 26, gap: 4 };

/// The sheet keeps its width whatever the window's is.
const sheet = (facts) => facts.probe(PLAIN, "glass").width + 2;

/// Where the page begins: at the trailing edge of the sheet.
export const besideSidebar = (facts) => sidebarGlass(facts).inset + sheet(facts);

export function tabSidebar(facts) {
  const glass = sidebarGlass(facts);
  const chosen = facts.probe(PLAIN, "chosen");
  const { height } = facts.frame(AROUND);
  const line = facts.probe(AROUND, "bottomLine");
  return {
    source: "tabView",
    hands: ["focused", "inactive"],
    open: [{ what: "The glass of the sidebar: the content behind it that shows through, and the light that grows along its rim" }],
    root: {
      name: "sidebar",
      source: "measured",
      style: { height: "100%", padding: glass.inset, paddingEnd: 0, color: "$label" },
      parts: [
        {
          name: "sheet",
          source: "measured",
          style: { position: "relative", direction: "column", width: sheet(facts), overflow: "hidden", paddingTop: chosen.y - glass.inset, ...glass.style },
          when: glass.when,
          parts: [
            ...["header", "content", "footer"].map((slot) => ({ name: slot === "content" ? "rows" : slot, only: [`slot:${slot}`], style: { direction: "column", marginX: chosen.x - glass.inset }, slot })),
            {
              name: "bottom-bar",
              source: "measured",
              only: ["slot:bottom-bar"],
              style: { position: "absolute", left: 0, right: 0, bottom: 0, height: height - glass.inset - line.y, direction: "column" },
              parts: [
                { name: "line", source: "measured", style: { height: line.height, background: facts.color("tabSidebarLine", AROUND, "bottomLine", "color") } },
                { name: "bar", source: "measured", style: { grow: 1, alignItems: "center", paddingX: 8, color: facts.color("tabSidebarBar", AROUND, "bottom", "color") }, slot: "bottom-bar" },
              ],
            },
          ],
        },
      ],
    },
  };
}

/// A row: a tab, the heading of a section, or what an app puts over and under the rows.
export function tabSidebarItem(facts) {
  const color = (token, id, probe) => facts.color(token, id, probe, "color");
  const chosen = facts.probe(PLAIN, "chosen");
  const heading = ["variant:section"];
  const focused = ["selected", "focused", "!inactive"];
  return {
    source: "tabView",
    root: {
      name: "row",
      source: "measured",
      style: {
        alignItems: "center", width: "fill", height: chosen.height, paddingStart: 6, paddingEnd: 10, borderRadius: corner(facts, PLAIN, "chosen", 4, "light"),
        whiteSpace: "nowrap", fontSize: 13, color: color("tabSidebarInk", PLAIN, "ink"),
      },
      when: [
        { if: ["selected"], style: { background: "$unemphasizedSelectedContent", color: color("tabSidebarChosenInk", PLAIN, "chosenInk") } },
        { if: focused, style: { background: "$selectedContent", color: "$onAccent" } },
        // The rows of a section begin right under its heading, which stands apart from those above.
        { if: heading, style: { height: 19, paddingBottom: 1, marginTop: 13, paddingStart: 4, fontSize: 11, fontWeight: 600, color: color("tabSidebarHeading", PLAIN, "heading") } },
      ],
      parts: [
        { name: "icon", source: "measured", only: ["slot:icon"], style: { width: ICONS.width, marginEnd: ICONS.gap, justifyContent: "center", alignItems: "center" }, slot: "icon" },
        { name: "label", style: { grow: 1, shrink: 1, minWidth: 0 }, slot: "label" },
        { name: "content", slot: "content" },
        {
          name: "badge",
          source: "measured",
          only: ["slot:badge"],
          style: { fontSize: 10, fontWeight: 600, color: color("tabSidebarBadge", PLAIN, "badge") },
          when: [
            { if: ["selected"], style: { color: color("tabSidebarChosenBadge", "page-sidebar-badge", "chosenBadge") } },
            { if: focused, style: { color: "$onAccent" } },
          ],
          slot: "badge",
        },
        { name: "trailing", slot: "trailing" },
      ],
    },
  };
}
