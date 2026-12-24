// The panels of a Flutter `ExpansionPanelList`. Those beside each other are one card, and an open
// panel stands apart from its neighbors, so the panels are grouped into the cards that they make.
//
// https://api.flutter.dev/flutter/material/ExpansionPanelList-class.html
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

/** The panels in cards: a new one begins before and after each open panel, but two open ones
 * without a closed one between them have one gap. */
function cardsOf(panels, isOpen) {
  const cards = [];
  panels.forEach((panel, at) => {
    if (at === 0 || isOpen(panel) || isOpen(panels[at - 1])) cards.push([]);
    cards.at(-1).push(panel);
  });
  return cards;
}

export const panelListActions = {
  /** `hands` are the style facts of the list that count for each card.
   * `opened` is the argument that names the open panel of a list with one at most, by the `value` of the panel. */
  panels(found, value, { platform, rule: { panels: rule }, given, facts }) {
    if (!Array.isArray(value) || !value.every(isNode)) return false;
    const open = own(given, rule.opened);
    const panels = open == null ? value : value.map((panel) => ({ ...panel, arguments: { ...panel.arguments, [rule.open]: own(panel.arguments, rule.value) === open } }));
    const cards = cardsOf(panels, (panel) => own(panel.arguments, rule.open) === true);
    const handed = facts.filter(({ path }) => rule.hands.includes(path));
    found.handed.push(...handed);
    (found.slots.content ??= []).push(...cards.map((content) => ({ control: { kind: rule.card }, content, facts: handed, platform })));
  },
};
