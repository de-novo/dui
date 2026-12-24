// The menus of iOS 26 (UIMenu): rows on a panel of glass, with a column for the marks of a state and one
// for the pictures. Another process draws none of it, but no call tells its places: they, the colors and
// the marks come from the pictures of a simulated iPhone.
import { round } from "../look-facts.mjs";
import { check, minus, sideChevron } from "../shapes.mjs";
import { CORNER } from "./bubble.mjs";
import { apart, placed } from "./shared.mjs";
import { bent, floats, rim } from "./sheets.mjs";

const [PLAIN, TITLED, ITEMS, SECTIONS] = ["menu-plain", "menu-titled", "menu-items", "menu-sections"];
/// The room above the first row and under the last one.
const ABOVE = 10;
/// A row: the lines of its title and of its second line, and the room above and under them.
const ROW = { title: 22, subtitle: 18, room: 10 };
const HEIGHT = ROW.title + 2 * ROW.room;
/// Where the words of a row begin: at the side of the menu, the name of a section, and beside both columns.
const START = { alone: 28, header: 27.33, columns: 79 };
/// The middle of the column of the pictures.
const PICTURES = 55;
const SECOND = 13;
const [STATES, ICONS] = ["has:state-column", "has:icon-column"];

export function menu(facts) {
  return {
    source: "menu",
    hands: ["number:state-column", "number:icon-column"],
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

/// A mark in a row of the page of all kinds of rows that begins `top` points under its corner.
function mark(facts, name, draw, top) {
  const box = facts.probe(ITEMS, name);
  return placed(facts, `menu-${name}`, box, draw(box, "drawn"), { x: 0, y: top });
}

/// A row that names a menu or a part of it: how high it is, and where its words stand.
function heading(facts, id, name, next) {
  const { y, height } = facts.probe(id, `words.${name}`);
  const [lines, whole] = [ROW.subtitle, round(next - ABOVE)];
  const top = round(y + height / 2 - ABOVE - lines / 2);
  return { paddingTop: top, paddingBottom: round(whole - lines - top) };
}

export function menuItem(facts) {
  const arrow = mark(facts, "arrow", (box, source) => sideChevron(box, "right", source), 280);
  const { left, ...arrowStyle } = arrow.style;
  const words = (name, style) => ({ name, only: [`slot:${name}`], slot: name, style });
  const ink = (token, name) => apart(facts, token, ITEMS, `words.${name}`, "color");
  const isHeading = "variant:section-header|title";
  // Three rows of the page with a title, and the first row under the name of a section.
  const [titled, section] = [facts.frame(TITLED).height - 2 * ABOVE - 2 * HEIGHT, facts.frame(SECTIONS).height - 2 * ABOVE - 3 * HEIGHT - separatorHeight()];
  return {
    source: "menu",
    open: [{ if: ["pressed"], what: "A row while it is touched: nothing touches the simulated screen" }],
    root: {
      name: "item",
      source: "measured",
      style: { position: "relative", width: "fill", minHeight: HEIGHT, paddingTop: ROW.room, paddingBottom: ROW.room, paddingStart: START.alone, paddingEnd: START.alone },
      when: [
        { if: [STATES, ICONS], style: { paddingStart: START.columns } },
        { if: [isHeading], style: { minHeight: 0, fontSize: SECOND, fontWeight: 600, paddingStart: START.alone, color: apart(facts, "menuHeader", SECTIONS, "words.header", "color") } },
        { if: ["variant:title"], style: { ...heading(facts, TITLED, "title", titled + ABOVE), fontWeight: 400 } },
        { if: ["variant:section-header"], style: { ...heading(facts, SECTIONS, "header", section + ABOVE), paddingStart: START.header } },
        { if: ["variant:destructive"], style: { color: ink("menuDestructive", "destructive") } },
        { if: ["disabled"], style: { color: ink("menuOff", "disabled") } },
      ],
      parts: [
        { ...mark(facts, "check", check, 112), only: ["checked"] },
        { ...mark(facts, "mixed", minus, 154), only: ["mixed"] },
        { name: "icon", only: ["slot:icon"], style: { position: "absolute", left: PICTURES, top: HEIGHT / 2, width: 0, height: 0, alignItems: "center", justifyContent: "center" }, slot: "icon" },
        {
          name: "words",
          style: { direction: "column", grow: 1, shrink: 1, minWidth: 0 },
          parts: [
            { ...words("label", { lineHeight: ROW.title }), when: [{ if: [isHeading], style: { lineHeight: ROW.subtitle } }] },
            words("subtitle", { fontSize: SECOND, lineHeight: ROW.subtitle, color: ink("menuSecond", "subtitle") }),
          ],
        },
        { ...arrow, style: { ...arrowStyle, right: round(facts.frame(ITEMS).width - left - arrowStyle.width) }, only: ["has:submenu"] },
      ],
    },
  };
}

/// The line between two parts of a menu, with the room around it.
const LINE = { above: 10, height: 1, below: 10 };
const separatorHeight = () => LINE.above + LINE.height + LINE.below;

export function menuSeparator(facts) {
  const { x, width } = facts.probe(SECTIONS, "line");
  return {
    source: "menu",
    root: {
      name: "room",
      style: { direction: "column", width: "fill", paddingTop: LINE.above, paddingBottom: LINE.below, paddingStart: x, paddingEnd: round(facts.frame(SECTIONS).width - x - width) },
      parts: [{ name: "line", source: "measured", style: { height: LINE.height, background: facts.color("menuLine", SECTIONS, "line", "color") } }],
    },
  };
}

/// The room around the words in the menu of a text: before and after each, more of it at both ends, and
/// what lifts them over the middle.
const WORDS = { size: 15, before: 15, after: 16, ends: 5, under: 1.33 };

/// The menu that opens over a text or a selection (UIEditMenuInteraction): words between thin lines.
export function editMenu(facts) {
  const id = "edit-menu";
  const { height } = facts.frame(id);
  const line = facts.probe(id, "line");
  return {
    source: "editMenu",
    open: [
      { what: "What shines through the glass; it is drawn as over a plain page" },
      { what: "A menu with more words than the screen is wide, which shows them page by page behind an arrow" },
    ],
    root: {
      name: "bar",
      source: "measured",
      style: {
        alignItems: "center", height, borderRadius: height / 2, paddingStart: WORDS.ends, paddingEnd: round(WORDS.ends + WORDS.before - WORDS.after), background: facts.color("editMenuSurface", id, "surface"),
        color: apart(facts, "editMenuInk", id, "words.label", "color"), boxShadow: `${rim(facts, "editMenuRim", id)}, ${floats("18")}`,
      },
      parts: [
        {
          name: "item",
          style: { alignItems: "center", height },
          repeat: "slot:content",
          parts: [
            { name: "line", only: ["!first"], style: { width: line.width, height: line.height, background: facts.color("editMenuLine", id, "line", "color") } },
            { name: "word", style: { alignItems: "center", paddingStart: WORDS.before, paddingEnd: WORDS.after, paddingBottom: WORDS.under, fontSize: WORDS.size, whiteSpace: "nowrap" }, slot: "item" },
          ],
        },
      ],
    },
  };
}
