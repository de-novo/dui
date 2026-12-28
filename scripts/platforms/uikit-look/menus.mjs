// The menus of iOS 26 (UIMenu): rows on a panel of glass. A part of a menu whose rows have marks of a
// state or pictures keeps a column for them in every row. Another process draws none of it, but no call
// tells its places: they, the colors and the marks come from the pictures of a simulated iPhone.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { check, minus, sideChevron } from "../shapes.mjs";
import { CORNER } from "./bubble.mjs";
import { apart, placed } from "./shared.mjs";
import { bent, floats, rim } from "./sheets.mjs";

const [PLAIN, TITLED, ITEMS, SECTIONS, HEADERS] = ["menu-plain", "menu-titled", "menu-items", "menu-sections", "menu-headers"];
/// The room above the first row and under the last one.
const ABOVE = 10;
/// A row: each line of its title and of its second text, the room above and under them, and that above
/// and under the title.
const ROW = { title: 20, subtitle: 18, room: 10, around: 1 };
const HEIGHT = ROW.title + 2 * (ROW.around + ROW.room);
/// Where the words of a row begin, and those that name a part; how much further the column of the
/// states and that of the pictures move them, and where the middle of a picture is.
const START = { row: 28, header: 27.33, states: 15, icons: 36, picture: 40 };
const SECOND = 13;
const [STATES, ICONS] = ["has:state-column", "has:icon-column"];
/// The line between two parts of a menu, with the room around it.
const LINE = { above: 10, height: 1, below: 10 };
const separatorHeight = LINE.above + LINE.height + LINE.below;

export function menu(facts) {
  return {
    source: "menu",
    open: [{ what: "What shines through the glass; it is drawn as over a plain page" }],
    root: {
      name: "menu",
      source: "measured",
      style: {
        position: "relative", direction: "column", width: facts.frame(PLAIN).width, paddingTop: ABOVE, paddingBottom: ABOVE, ...bent(CORNER), overflow: "hidden",
        background: facts.color("menuSurface", PLAIN, "surface"), color: apart(facts, "menuInk", PLAIN, "words.label", "color"), boxShadow: `${rim(facts, "menuRim", PLAIN)}, ${floats("18")}`,
      },
      parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
    },
  };
}

/// A mark in the middle of its row, as the page of all kinds of rows has it.
function mark(facts, name, draw) {
  const box = facts.probe(ITEMS, name);
  const { style, ...part } = placed(facts, `menu-${name}`, box, draw(box, "drawn"));
  return { ...part, style: { ...style, top: "50%", marginTop: round(-box.height / 2) } };
}

/// A row that names a menu or a part of it: how high it is, and where its words stand.
function heading(facts, id, name, height) {
  const mark = facts.probe(id, `words.${name}`);
  const top = round(mark.y + mark.height / 2 - ABOVE - ROW.subtitle / 2);
  return { paddingTop: top, paddingBottom: round(height - ROW.subtitle - top) };
}

/// The line across a menu, from side to side.
function across(facts) {
  const { x, width } = facts.probe(SECTIONS, "line");
  return { left: x, right: round(facts.frame(SECTIONS).width - x - width), line: { height: LINE.height, background: facts.color("menuLine", SECTIONS, "line", "color") } };
}

/// The colors of a row, by what it is.
function inks(facts) {
  const ink = (token, name) => apart(facts, token, ITEMS, `words.${name}`, "color");
  return [
    { if: ["variant:destructive"], style: { color: ink("menuDestructive", "destructive") } },
    { if: ["disabled"], style: { color: ink("menuOff", "disabled") } },
  ];
}

/// The title of a menu, and the name of a part of it.
function headings(facts) {
  const rows = (id, count) => facts.frame(id).height - 2 * ABOVE - count * HEIGHT;
  return [
    { if: ["variant:section-header|title"], style: { minHeight: 0, fontSize: SECOND, color: apart(facts, "menuHeader", SECTIONS, "words.header", "color") } },
    { if: ["variant:title"], style: heading(facts, TITLED, "title", rows(TITLED, 2)) },
    { if: ["variant:section-header"], style: { ...heading(facts, SECTIONS, "header", rows(SECTIONS, 3) - separatorHeight), fontWeight: 600, paddingStart: START.header } },
  ];
}

export function menuItem(facts) {
  const { left, ...arrow } = mark(facts, "arrow", (box, source) => sideChevron(box, "right", source)).style;
  const line = across(facts);
  const start = (...columns) => ({ paddingStart: START.row + columns.reduce((sum, name) => sum + START[name], 0) });
  const picture = (at) => ({ position: "absolute", left: at, top: "50%", width: 0, height: 0, alignItems: "center", justifyContent: "center" });
  const words = (name, style) => ({ name, only: [`slot:${name}`], slot: name, style });
  return {
    source: "menu",
    open: [{ if: ["pressed"], what: "A row while it is touched: nothing touches the simulated screen" }],
    root: {
      name: "item",
      source: "measured",
      style: { position: "relative", width: "fill", minHeight: HEIGHT, paddingTop: ROW.room, paddingBottom: ROW.room, ...start(), paddingEnd: START.row },
      when: [{ if: [STATES], style: start("states") }, { if: [ICONS], style: start("icons") }, { if: [STATES, ICONS], style: start("states", "icons") }, ...headings(facts), ...inks(facts)],
      parts: [
        { ...mark(facts, "check", check), only: ["checked"] },
        { ...mark(facts, "mixed", minus), only: ["mixed"] },
        { name: "icon", only: ["slot:icon"], style: picture(START.picture), when: [{ if: [STATES], style: { left: START.picture + START.states } }], slot: "icon" },
        {
          name: "words",
          style: { direction: "column", grow: 1, shrink: 1, minWidth: 0 },
          parts: [
            { ...words("label", { lineHeight: ROW.title, paddingTop: ROW.around, paddingBottom: ROW.around }), when: [{ if: ["variant:section-header|title"], style: { lineHeight: ROW.subtitle, paddingTop: 0, paddingBottom: 0 } }] },
            words("subtitle", { fontSize: SECOND, lineHeight: ROW.subtitle, color: apart(facts, "menuSecond", ITEMS, "words.subtitle", "color") }),
          ],
        },
        { name: "arrow", glyph: "menu-arrow", only: ["has:submenu"], style: { ...arrow, right: round(facts.frame(ITEMS).width - left - arrow.width) } },
        // The title of a menu that begins with a part of its own stands over a line.
        { name: "line", only: ["variant:title", "has:line"], style: { position: "absolute", left: line.left, right: line.right, top: round(facts.probe(HEADERS, "line").y - ABOVE), ...line.line } },
      ],
    },
  };
}

export function menuSeparator(facts) {
  const { left, right, line } = across(facts);
  return {
    source: "menu",
    root: {
      name: "room",
      style: { direction: "column", width: "fill", paddingTop: LINE.above, paddingBottom: LINE.below, paddingStart: left, paddingEnd: right },
      parts: [{ name: "line", source: "measured", style: line }],
    },
  };
}
