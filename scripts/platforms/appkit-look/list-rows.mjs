// What an app says of single rows in a list of SwiftUI: a badge at the end, a view behind the row,
// the color of an icon and the lines beside it; and the bands behind every second row.
import { round } from "./facts.mjs";
import { bandCorner, restBands } from "./tables.mjs";

const SIDEBAR = ["variant:sidebar"];
const FLAT = "variant:plain|bordered";
const [BADGES, ICONS, SIDEBAR_BADGES, SIDEBAR_ICONS] = ["badges", "icons"].flatMap((part) => [`list-${part}`, `list.sidebar-${part}`]).toSorted();
/// The lists whose icons have the accent color; in a sidebar they have that of the text.
export const IN_LIST = "number:in-list=1 if variant:inset|plain|bordered";
export const ICONS_HANDED = [IN_LIST, "number:in-sidebar=1 if variant:sidebar", "number:monochrome"];

/// A badge: a small text, or one on a red capsule when the app wants it to stand out.
export function badge(facts) {
  const [capsule, words] = [facts.probe(BADGES, "badge1"), facts.probe(BADGES, "badge3")];
  const pale = { color: facts.color("sidebarBadge", SIDEBAR_BADGES, "badge0", "color") };
  return {
    name: "badge",
    source: "measured",
    style: {
      alignItems: "center", justifyContent: "center", height: capsule.height, borderRadius: capsule.height / 2, whiteSpace: "nowrap",
      paddingX: round(capsule.x + capsule.width - words.x - words.width - words.bearing / 2), fontSize: words.fontSize, fontWeight: 500, color: "$secondaryLabel",
    },
    when: [
      { if: SIDEBAR, style: pale },
      { if: ["has:prominentBadge"], style: { background: facts.color("listBadge", BADGES, "shape1", "color"), color: "$onAccent", minWidth: capsule.width } },
      { if: ["has:prominentBadge", ...SIDEBAR], style: { background: facts.color("sidebarListBadge", SIDEBAR_BADGES, "shape1", "color") } },
      { if: ["has:prominentBadge", "inactive"], style: { color: "$secondaryLabel" } },
      // SwiftUI draws the one that shall stand out less like any other.
      { if: ["has:paleBadge", ...SIDEBAR], style: pale },
    ],
    slot: "badge",
  };
}

/// A view of the app behind the whole row.
export const background = { name: "background", only: ["slot:background"], style: { position: "absolute", inset: 0, direction: "column", alignItems: "stretch" }, slot: "background", stretch: true };

/// An icon in a row: in the middle of a column of its own, in the accent color of the app.
export function iconInRow(facts, gap) {
  const column = (id) => {
    const icon = facts.probe(id, "icon2");
    return { icon };
  };
  void column;
  return {
    gap,
    colors: [
      { if: ["has:in-list"], style: { color: facts.color("listIcon", ICONS, "icon0", "color") } },
      { if: ["has:in-list", "has:monochrome"], style: { color: "$secondaryLabel" } },
    ],
  };
}

/// The bands behind every second row, also where no row stands.
export function bands(facts, inset, height) {
  const ends = [{ if: [`!${FLAT}`], style: { left: inset, right: inset, borderRadius: bandCorner(facts) } }];
  return {
    band: { name: "band", source: "measured", only: ["has:striped", "odd"], style: { position: "absolute", inset: 0, background: "$tableBand" }, when: ends },
    rest: { name: "rest", only: ["has:striped"], ...restBands(height, ends) },
  };
}
