// The bar of tabs that an iPad shows over the top of its page, where the window is wide: which tabs
// it lists and in which order, and whether it has the button that opens the sidebar. An iPhone and a
// narrow window have the bar at the bottom, which lists every tab.
import { plan } from "./control-resolution.mjs";
import { holds } from "./widgets.mts";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The bar of `pages` at the top, or nothing when it stands at the bottom. `place` names the argument
 * with which a tab asks for a place: `pinned` ones end the bar as a picture alone, and `hidden` lists
 * the places that only the sidebar has. */
export function barAtTop(pages, { top }, given) {
  if (!top || !holds(top, given)) return;
  const places = pages.map((page) => own(page.arguments, top.place));
  const { order, pinned, numbers } = plan("top", { hidden: top.hidden, places, opens: holds({ when: top.opens }, given) });
  const icons = new Set(pinned.map((i) => pages[i]));
  return { pages: order.map((i) => pages[i]), isPinned: (page) => icons.has(page), numbers };
}

/** An entry that the bar shows as its picture alone. */
export const asPinned = (entry) => ({ ...entry, control: { kind: "tab-bar-item", variant: "pinned" } });
