// The styles of a window's bar (`NSWindow.ToolbarStyle`), which are numbers of the bar that it
// hands to its items: `unified` is the bar without one.

import { round } from "../../../target/look-tools/look-facts.cjs";

export const PLAIN = "navigation-bar";
export const id = (name) => `${PLAIN}-${name}`;

/// The styles in which the items stand in a row of their own, under the buttons and the title.
export const TWO_ROWS = ["expanded", "preference"];
export const BAR_STYLES = ["compact", ...TWO_ROWS];
/// The numbers of a window that the bar and its items need too.
export const STYLE_NUMBERS = BAR_STYLES.map((name) => `number:${name}`);
/// What the bar hands to its items: its style, and that they begin where the title would.
export const HANDED = [...STYLE_NUMBERS, "number:clear-titlebar", "number:untitled=1 if !slot:title|subtitle"];

/// What makes AppKit draw the tall bar.
export const TOOLS = ["slot:leading|trailing|toolbar|center"];
/// Items beside the title.
export const BESIDE = [...TOOLS, `!has:${TWO_ROWS.join("|")}`];

/// Nothing is written in the bar, so its items begin where the title would.
export const UNTITLED = ["!slot:title|subtitle"];

/// A text of the picture `name`, with its frame and its font.
export const labelled = (facts, name, text) => facts.case(name).parts.labels.find((label) => label.text === text);

/// A condition for each style with its own style of the part.
export const perStyle = (styleOf, more = []) => BAR_STYLES.map((name) => ({ if: [`has:${name}`, ...more], style: styleOf(name) }));

const framesOf = (facts, name) => facts.case(id(name)).parts.buttons.map(({ frame }) => frame).filter(({ width }) => width !== 14).sort((a, b) => a.x - b.x);

/// The frames of the two items, an icon and the text "Save", that the host puts in each style.
export function itemsOf(facts, name) {
  const [icon, words] = framesOf(facts, name);
  return { icon, words, text: labelled(facts, id(name), "Save").frame };
}

/// The room between two texts of a style, and what an icon and icons on one piece of glass keep
/// around themselves beside it; `between` is the room between two such icons.
export function roomsOf(facts, name) {
  const [first, second, save, open] = framesOf(facts, `${name}-more`);
  const { icon, words } = itemsOf(facts, name);
  const room = (a, b) => round(b.x - a.x - a.width);
  const gap = room(save, open);
  return { gap, icon: round(room(icon, words) - gap), group: round(room(second, save) - gap), between: room(first, second) };
}
