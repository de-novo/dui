// The panes of a split view whose items are objects: which side of the view each stands on,
// and the bars that AppKit keeps over and under what it shows.
import { between } from "./overlays.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** What a pane shows, and its place: by the initializer that made it, or by its behavior. */
function paneOf(given, { panes, behavior: [argument, places] }) {
  const name = Object.keys(panes).find((one) => isNode(own(given, one)));
  return name && { view: given[name], slot: own(places, lastName(given[argument])) ?? panes[name] };
}

/** What a pane shows, between its bars when it has some. */
function withBars(view, given, { bars, inset }) {
  const [top, bottom] = [own(given, bars.top), own(given, bars.bottom)];
  return top?.length || bottom?.length ? between(view, { top, bottom, inset }) : view;
}

/** The panes of a split view. One that the person closed takes no room. */
export function panes(found, items, { rule }) {
  if (!Array.isArray(items) || !items.every(isNode)) return false;
  const open = items.map((item) => item.arguments ?? {}).filter((given) => own(given, rule.closed) !== true);
  const read = open.map((given) => [paneOf(given, rule), given]);
  if (read.some(([pane]) => !pane)) return false;
  for (const [{ view, slot }, given] of read) (found.slots[slot] ??= []).push(withBars(view, given, rule));
}
