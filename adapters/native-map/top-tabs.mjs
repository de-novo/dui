// The bar of tabs that an iPad shows over the top of its page, where the window is wide: which tabs
// it lists and in which order, and whether it has the button that opens the sidebar. An iPhone and a
// narrow window have the bar at the bottom, which lists every tab.
import { holds } from "./rule-conditions.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The bar of `pages` at the top, or nothing when it stands at the bottom. `place` names the argument
 * with which a tab asks for a place: `pinned` ones end the bar as a picture alone, and `hidden` lists
 * the places that only the sidebar has. */
export function barAtTop(pages, { top }, given) {
  if (!top || !holds(top, given)) return;
  const { hidden = [], place } = top;
  const placeOf = (page) => lastName(own(page.arguments, place));
  const seen = pages.filter((page) => !hidden.includes(placeOf(page)));
  const isPinned = (page) => placeOf(page) === "pinned";
  const opens = holds({ when: top.opens }, given);
  return { pages: [...seen.filter((page) => !isPinned(page)), ...seen.filter(isPinned)], isPinned, numbers: { "top-tabs": 1, ...(opens ? { "sidebar-button": 1 } : {}) } };
}

/** An entry that the bar shows as its picture alone. */
export const asPinned = (entry) => ({ ...entry, control: { kind: "tab-bar-item", variant: "pinned" } });
