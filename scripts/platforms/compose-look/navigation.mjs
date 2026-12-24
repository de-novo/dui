// The expressive navigation of the `compose` look: the short bar, whose items have their icon
// above or beside the label, the wide rail, collapsed and expanded, and the app bar with two
// rows.
import { answer, clone, extend, frame, size, typeOf, withVariants } from "./entries.mjs";
import { corners } from "./shapes.mjs";
import { layersOf } from "./state-layers.mjs";

const label = (facts, id) => facts.cases[id].parts.labels[0].frame;

/// The colors of an item in its states. A label beside its icon lies on the indicator, so it
/// takes another color than one below it.
function itemColors(facts, tokens, id, beside) {
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const states = (rest, selected, disabled) => ({
    style: { color: color(rest) },
    when: [{ if: ["selected"], style: { color: color(selected) } }, { if: ["disabled"], style: { color: color(disabled) } }],
  });
  return { icon: states("icon", "selectedIcon", "disabledIcon"), label: states("label", beside ? "selectedLabelStart" : "selectedLabelTop", "disabledLabel"), indicator: color("selectedIndicator") };
}

/// One item, drawn while `only` holds: its icon in an indicator, and its label below it or in
/// the indicator too.
function item(base, facts, tokens, { id, name, only, beside }) {
  const colors = itemColors(facts, tokens, id, beside);
  const { frame: whole, ownFrame = whole } = facts.cases[id].geometry;
  const [mark, text] = [frame(facts, id, "block"), label(facts, id)];
  const { type } = typeOf(base, facts, id);
  const icon = { name: "icon", style: { square: mark.width, ...colors.icon.style }, when: colors.icon.when };
  const icons = ["icon", "content"].map((slot) => ({ ...clone(icon), name: slot, slot }));
  const words = { name: "label", type, style: { whiteSpace: "nowrap", ...colors.label.style }, when: colors.label.when, slot: "label" };
  const chosen = [{ if: ["selected"], style: { background: colors.indicator } }];
  const round = { alignItems: "center", borderRadius: 9999 };
  const layers = layersOf(base, "$onSurface");
  if (beside) {
    const start = indicatorStart(facts, id);
    return {
      name, only,
      style: { paddingStart: start },
      parts: [{ name: "indicator", style: { ...round, height: ownFrame.height, paddingX: mark.x - start, gap: text.x - mark.x - mark.width }, when: chosen, parts: [...icons, words, ...layers] }],
    };
  }
  // The indicator is as high as the room between the item's edge and the label, less the gap.
  const [width, height] = INDICATOR;
  const top = mark.y - (height - mark.height) / 2;
  return {
    name, only,
    style: { direction: "column", alignItems: "center", paddingTop: top, gap: text.y - top - height, minHeight: whole.height, minWidth: whole.width },
    parts: [{ name: "indicator", style: { ...round, justifyContent: "center", width, height }, when: chosen, parts: [...icons, ...layers] }, words],
  };
}

/// The indicator behind an icon above its label, in the pictures of a selected item
/// (tab-bar-item.short-compose-selected-light@2x, rows and columns through the icon).
const INDICATOR = [56, 32];

/// Where the indicator of an expanded rail's item starts: the rail's own inset, which a bar
/// does not have (navigation-rail-item.wide-compose-expanded-selected-light@2x, row 60).
const indicatorStart = (_, id) => (id.startsWith("navigation-rail-item") ? 20 : 0);

/// An item of a floating bar: its icon and label share one round indicator. Desktop Compose
/// 1.13 does not have it, so the sizes are the published ones of FloatingNavigationBarItem
/// (`floatingBar` of the look's sources) and the colors those of the short bar's item, which
/// it names too.
const FLOATING = {
  "variant:floating": { direction: "column", paddingX: 16, gap: 0 },
  "variant:floating-start": { direction: "row", paddingX: 20, gap: 4 },
};
function floatingItem(base, facts, tokens) {
  const id = "tab-bar-item.short-start-compose";
  const { parts: [{ when, parts }] } = item(base, facts, tokens, { id, name: "floating", beside: true });
  return Object.entries(FLOATING).map(([variant, along]) => ({
    name: variant.split(":")[1], source: "floatingBar", only: [variant],
    style: { ...along, alignItems: "center", justifyContent: "center", minWidth: 72, minHeight: 56, paddingY: 4, borderRadius: 9999 },
    when: clone(when), parts: clone(parts),
  }));
}

const NO_ROOM = { padding: 0, paddingTop: 0, paddingBottom: 0, gap: 0 };

export function tabBarItem(entry, facts, tokens, base) {
  const one = (variant, name, isBeside) => item(base, facts, tokens, { id: `tab-bar-item.${variant}-compose`, name, only: [`variant:${variant}`], beside: isBeside });
  const drawn = [one("short", "above", false), one("short-start", "beside", true), ...floatingItem(base, facts, tokens)];
  return withVariants(entry, "short|short-start|floating|floating-start", { ...NO_ROOM, minWidth: 0 }, drawn);
}

export function tabBar(entry, facts, tokens) {
  const id = "tab-bar.short-compose";
  return extend(entry, ({ root }) => {
    const style = { height: facts.cases[id].geometry.frame.height, gap: 0, alignItems: "center", flexShareRounding: "device-pixel", background: tokens.of(answer(facts, id, (one) => one.colors.container)) };
    // Centered items keep a share of the bar free at both sides, less for each item up to six.
    const free = [0, 1, 2, 3, 4, 5, 6].map((others) => ({ if: ["variant:short", "has:centered", ...(others ? [`more:content=${others}`] : [])], style: { paddingX: { percent: others < 6 ? 30 - 5 * others : 0 } } }));
    (root.when ??= []).push({ if: ["variant:short"], style }, ...free);
  });
}

export function railItem(entry, facts, tokens, base) {
  const id = "navigation-rail-item.wide-compose";
  const above = item(base, facts, tokens, { id, name: "above", only: ["variant:wide", "!expanded"], beside: false });
  const aside = item(base, facts, tokens, { id: `${id}-expanded`, name: "beside", only: ["variant:wide", "expanded"], beside: true });
  return withVariants(entry, "wide", { ...NO_ROOM, minWidth: 0, alignItems: "start" }, [above, aside]);
}

/// A rail whose width follows `expanded`. An expanded modal rail stands over the screen with a
/// scrim, and the room of the collapsed one stays in the page.
export function rail(entry, facts, tokens) {
  const id = (state) => `navigation-rail.wide-compose${state}`;
  const modal = "navigation-rail.wide-modal-compose-expanded";
  const color = (name) => tokens.of(answer(facts, modal, (one) => one.colors[name]));
  const at = (state, name) => frame(facts, id(state), name);
  const [narrow, wide] = ["", "-expanded"].map((state) => at(state, "rail").width);
  const [header, first, second] = [at("", "header"), at("", "itemHome"), at("", "itemSearch")];
  const over = ["variant:wide-modal", "expanded"];
  const panel = {
    name: "panel",
    style: { direction: "column", height: "fill", minWidth: narrow, paddingTop: header.y, background: color("container"), color: color("content") },
    when: [
      { if: ["expanded"], style: { minWidth: wide } },
      { if: over, style: { position: "fixed", top: 0, bottom: 0, left: 0, background: color("modalContainer"), color: color("modalContent"), ...corners(size(facts, modal, (one) => one.corners.modalExpanded)) } },
    ],
    parts: [
      { name: "header", style: { paddingBottom: first.y - header.y - header.height }, slot: "header" },
      {
        name: "items",
        style: { direction: "column", gap: second.y - first.y - first.height },
        when: [{ if: ["expanded"], style: { gap: 0 } }],
        parts: [{ name: "item", style: { minHeight: first.height, justifyContent: "center", alignItems: "center" }, when: [{ if: ["expanded"], style: { minHeight: 0, justifyContent: "start" } }], repeat: "slot:content", slot: "item" }],
      },
    ],
  };
  const scrim = { name: "scrim", only: over, style: { position: "fixed", inset: 0, background: color("modalScrim") } };
  return withVariants(entry, "wide|wide-modal", { ...NO_ROOM, alignItems: "stretch", width: "fit", minWidth: narrow, background: "#00000000" }, [scrim, panel]);
}

/// The app bar with a row for the icons and a row for the title, with a subtitle or without.
export function navigationBar(entry, facts, tokens) {
  const id = "navigation-bar.two-rows-compose";
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const [bare, full] = [id, `${id}-subtitle`].map((one) => facts.cases[one]);
  const leading = frame(facts, id, "leading");
  // The icons stand in the middle of the first row.
  const row = leading.y * 2 + leading.height;
  const title = bare.parts.labels[0].frame;
  const text = (name, type, slot) => ({ name, type, style: { whiteSpace: "nowrap", color: color(slot) }, slot });
  const ends = { alignItems: "center" };
  const rows = [
    {
      name: "icons",
      style: { ...ends, height: row, paddingX: leading.x, justifyContent: "spaceBetween" },
      parts: [
        { name: "leading", style: { ...ends, color: color("navigation") }, slot: "leading" },
        { name: "space", style: { grow: 1 } },
        { name: "actions", style: { ...ends, color: color("actions") }, slot: "actions" },
      ],
    },
    {
      name: "titles",
      style: { direction: "column", justifyContent: "end", height: bare.geometry.frame.height - row, paddingX: title.x },
      when: [{ if: ["slot:subtitle"], style: { height: full.geometry.frame.height - row } }],
      parts: [text("title", "headlineMedium", "title"), text("subtitle", "labelLarge", "subtitle")],
    },
  ];
  const reset = { ...NO_ROOM, paddingX: 0, direction: "column", alignItems: "stretch", background: color("container") };
  const made = withVariants(entry, "two-rows", reset, rows);
  made.open.push({ if: ["variant:two-rows"], what: "The title of a bar with two rows moves into the first one while the page scrolls" });
  return made;
}
