// What an app says of single rows in a list of SwiftUI: a badge at the end, a view behind the row,
// the color of an icon and the lines beside it; and the bands behind every second row.
import { channels, round } from "../../../target/look-tools/look-facts.cjs";
import { bandCorner, restBands } from "./tables.mjs";

const SIDEBAR = ["variant:sidebar"];
const FLAT = "variant:plain|bordered";
const [BADGES, ICONS, SIDEBAR_BADGES, SIDEBAR_ICONS] = ["badges", "icons"].flatMap((part) => [`list-${part}`, `list.sidebar-${part}`]).toSorted();
/// The lists whose icons have the accent color; in a sidebar they have that of the text.
export const IN_LIST = "number:in-list=1 if variant:inset|plain|bordered";
export const ICONS_HANDED = ["size", IN_LIST, "number:in-sidebar=1 if variant:sidebar", "number:monochrome", "number:on-accent=1 if selected focused"];

/// A badge: a small text, or one on a red capsule when the app wants it to stand out.
export function badge(facts) {
  const [capsule, words] = [facts.probe(BADGES, "badge1"), facts.probe(BADGES, "badge3")];
  const pale = { color: facts.color("sidebarBadge", SIDEBAR_BADGES, "badge0", "color") };
  const inSidebar = { color: facts.color("sidebarChosenBadge", "list.sidebar-dressed-chosen", "badge1", "color") };
  return {
    name: "badge",
    source: "measured",
    style: {
      alignItems: "center", justifyContent: "center", height: capsule.height, borderRadius: capsule.height / 2, whiteSpace: "nowrap",
      paddingX: round(capsule.x + capsule.width - words.x - words.width - words.bearing / 2), fontSize: words.fontSize, fontWeight: 500, color: "$secondaryLabel",
    },
    when: [
      { if: ["inactive"], style: { color: "$tertiaryLabel" } },
      { if: SIDEBAR, style: pale },
      { if: ["selected", ...SIDEBAR], style: inSidebar },
      { if: ["selected", "focused", "!inactive"], style: { color: "$onAccent" } },
      { if: ["has:prominentBadge"], style: { background: facts.color("listBadge", BADGES, "shape1", "color"), color: "$onAccent", minWidth: capsule.width } },
      { if: ["has:prominentBadge", ...SIDEBAR], style: { background: facts.color("sidebarListBadge", SIDEBAR_BADGES, "shape1", "color") } },
      { if: ["has:prominentBadge", "inactive"], style: { color: "$tertiaryLabel" } },
      // SwiftUI draws the one that shall stand out less like any other.
      { if: ["has:paleBadge", ...SIDEBAR], style: pale },
    ],
    slot: "badge",
  };
}

/// A view of the app behind the whole row.
export const background = { name: "background", only: ["slot:background"], style: { position: "absolute", inset: 0, direction: "column", alignItems: "stretch" }, slot: "background", stretch: true };

/// The words of a sidebar let a view behind their row through. In a window behind others they take
/// the same from each channel of that view instead, or add it in the dark.
export function wordsOverBackground(facts) {
  // The view behind the first row has some green and no red.
  const shown = (scheme) => {
    const [words, ground] = ["words0", "ground0"].map((name) => channels(facts.probe("list.sidebar-dressed", name, scheme).color));
    return { through: (words[1] - words[0]) / ground[1], moved: Math.abs(words[1] - ground[1]) / 255 };
  };
  const written = (share) => Math.round(share * 255).toString(16).padStart(2, "0");
  const ink = (token, share) => {
    facts.add(token, { light: `#000000${written(share("light"))}`, dark: `#ffffff${written(share("dark"))}`, source: "measured" });
    return `$${token}`;
  };
  const only = ["slot:background", ...SIDEBAR, "!selected"];
  const inactive = ink("sidebarListInkOverInactive", (scheme) => shown(`${scheme}-inactive`).moved);
  return [
    { if: only, style: { color: ink("sidebarListInkOver", (scheme) => 1 - shown(scheme).through) } },
    { if: [...only, "inactive"], style: { color: inactive, blendMode: "plus-darker" } },
    { if: [...only, "inactive", "scheme:dark"], style: { blendMode: "plus-lighter" } },
  ];
}

/// Where the words of a label begin in a row, after its icon.
export function wordsStart(facts) {
  const words = facts.probe(ICONS, "words0");
  return round(words.x - words.bearing - facts.case(ICONS).parts.cells[0].x);
}

/// The icon of a label in a row: in the middle of a column of its own, in the accent color of the
/// app. In a sidebar it has the color of the words, and keeps it in a window behind others.
export function iconInRow(facts, gap) {
  const start = facts.case(ICONS).parts.cells[0].x;
  // The row leaves its own room beside the column.
  const column = (id) => {
    const [icon, words] = [facts.probe(id, "icon0"), facts.probe(id, "words0")];
    const width = round(2 * (icon.topX - start));
    return { width, shrink: 0, marginEnd: round(words.x - words.bearing - start - width - gap), justifyContent: "center" };
  };
  return [
    { if: ["has:in-list"], style: { ...column(ICONS), color: facts.color("listIcon", ICONS, "icon0", "color") } },
    { if: ["has:in-list", "has:monochrome"], style: { color: "$secondaryLabel" } },
    { if: ["has:in-sidebar"], style: { ...column(SIDEBAR_ICONS), color: facts.color("sidebarIcon", SIDEBAR_ICONS, "icon0", "color") } },
    ...Object.entries(SIZED).map(([size, id]) => ({ if: ["has:in-sidebar", `size:${size}`], style: column(id) })),
    // Beside the text of a table's cell an image without colors of its own stands back.
    { if: ["has:in-row"], style: { color: "$secondaryLabel" } },
    { if: ["has:in-sidebar-row"], style: { color: facts.color("sidebarRowIcon", "table.source-list-outline-icons", "icon0") } },
    // In a window behind others the icon of the chosen row keeps the accent color.
    { if: ["has:in-sidebar-row", "has:on-accent"], style: { color: facts.color("sidebarChosenRowIcon", "table.source-list-outline-icons-chosen-focused", "icon0") } },
    { if: ["has:on-accent", "!inactive"], style: { color: "$onAccent" } },
  ];
}

/// The rows of a sidebar in the other sizes that the user of the system can choose.
const SIZED = { small: "list.sidebar-small-rows", large: "list.sidebar-large-rows" };
export const sizedRows = (facts) =>
  Object.entries(SIZED).map(([size, id]) => {
    const { rowHeight, rows } = facts.case(id).parts;
    // The badge of the third row makes a small row higher.
    const room = SIZED.small === id ? round((rows[2].height - facts.probe(BADGES, "badge1").height) / 2) : 0;
    return { if: [...SIDEBAR, `size:${size}`], style: { minHeight: rowHeight, fontSize: facts.probe(id, "words1").fontSize, ...(room ? { paddingY: room } : {}) } };
  });

/// The bands behind every second row, also where no row stands.
export function bands(facts, inset, height) {
  const ends = [{ if: [`!${FLAT}`], style: { left: inset, right: inset, borderRadius: bandCorner(facts) } }];
  return {
    band: { name: "band", source: "measured", only: ["has:striped", "odd"], style: { position: "absolute", inset: 0, background: "$tableBand" }, when: ends },
    rest: { name: "rest", only: ["has:striped"], ...restBands(height, ends) },
  };
}
