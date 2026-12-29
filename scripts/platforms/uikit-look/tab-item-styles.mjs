// The labels of a tab bar whose items an application gives the inline or the compact style
// (`UITabBarItemAppearance(style:)`) under their pictures: larger letters, nearer to the picture. The
// pictures of an iPhone say by how much; the bar itself is the one of the UIKit host.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { font } from "./shared.mjs";

/// The styles of the items, and the number of the bar that asks for each.
export const ITEM_STYLES = { inline: "inline-items", compact: "compact-items" };

/// The label of the item, chosen or not, in one of the pictures. UIKit has a label for both looks.
function labelOf(facts, id, isChosen) {
  const [chosen, plain] = facts.case(id).parts.labels.filter(({ text }) => text === "One");
  return isChosen ? chosen : plain;
}

/// The label of the items in these styles.
function styled(facts, label) {
  const { top } = label.style;
  const usual = labelOf(facts, "tab-bar", false).frame.y;
  const look = (style, isChosen) => {
    const one = labelOf(facts, `tab-bar-${style}`, isChosen);
    return { ...font(one), top: round(top + one.frame.y - usual), lineHeight: one.frame.height };
  };
  const when = Object.entries(ITEM_STYLES).flatMap(([style, number]) => [
    { if: [`has:${number}`], style: look(style, false) },
    { if: [`has:${number}`, "selected"], style: look(style, true) },
  ]);
  return { ...label, when: [...label.when, ...when] };
}

/// The bar and its item with these styles.
export function withItemStyles(facts, bar, item) {
  const parts = item.root.parts.map((part) => (part.name === "label" ? styled(facts, part) : part));
  const hands = Object.values(ITEM_STYLES).map((number) => `number:${number}`);
  return { "tab-bar": { ...bar, hands: [...(bar.hands ?? []), ...hands] }, "tab-bar-item": { ...item, root: { ...item.root, parts } } };
}
