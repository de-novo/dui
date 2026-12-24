// The styles of a window's bar (`NSWindow.ToolbarStyle`), which are numbers of the bar that it
// hands to its items: `unified` is the bar without one.

export const PLAIN = "navigation-bar";
export const id = (name) => `${PLAIN}-${name}`;

/// The styles in which the items stand in a row of their own, under the buttons and the title.
export const TWO_ROWS = ["expanded", "preference"];
export const BAR_STYLES = ["compact", ...TWO_ROWS];
export const HANDED = BAR_STYLES.map((name) => `number:${name}`);

/// What makes AppKit draw the tall bar.
export const TOOLS = ["slot:leading|trailing|toolbar|center"];
/// Items beside the title.
export const BESIDE = [...TOOLS, `!has:${TWO_ROWS.join("|")}`];

/// A text of the picture `name`, with its frame and its font.
export const labelled = (facts, name, text) => facts.case(name).parts.labels.find((label) => label.text === text);

/// A condition for each style with its own style of the part.
export const perStyle = (styleOf, more = []) => BAR_STYLES.map((name) => ({ if: [`has:${name}`, ...more], style: styleOf(name) }));

/// The frames of the two items, an icon and the text "Save", that the host puts in each style.
export function itemsOf(facts, name) {
  const { labels, buttons } = facts.case(id(name)).parts;
  const [icon, words] = buttons.map(({ frame }) => frame).filter(({ width }) => width !== 14).sort((a, b) => a.x - b.x);
  return { icon, words, text: labels.find(({ text }) => text === "Save").frame };
}
