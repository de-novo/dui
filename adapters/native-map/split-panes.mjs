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
function withBars(view, given, { bars, inset, insetBy }) {
  const [top, bottom] = [own(given, bars.top), own(given, bars.bottom)];
  return top?.length || bottom?.length ? between(view, { top, bottom, inset, insetBy }) : view;
}

/** A pane that is never thinner or thicker than its item says. A negative thickness says nothing. */
function sized(view, given, { sizes = {} }) {
  const declares = Object.entries(sizes).flatMap(([name, property]) => (own(given, name) > 0 ? [[property, given[name]]] : []));
  return declares.length ? { type: "pane", declares: [...declares, ["display", "flex"], ["direction", "column"], ["alignSelf", "stretch"], ["grow", 1]], children: [view] } : view;
}

/** The panes of a split view. One that the person closed takes no room. */
export function panes(found, items, { rule }) {
  if (!Array.isArray(items) || !items.every(isNode)) return false;
  const open = items.map((item) => item.arguments ?? {}).filter((given) => own(given, rule.closed) !== true);
  const read = open.map((given) => [paneOf(given, rule), given]);
  if (read.some(([pane]) => !pane)) return false;
  for (const [{ view, slot }, given] of read) (found.slots[slot] ??= []).push(sized(withBars(view, given, rule), given, rule));
}

/** What the content of a split view says of its bar, without a search field whose placement puts it
 * into a pane (`placement`): that one stands over what the pane (`into`) shows, as `makes` has it.
 * `said` are the arguments for the widgets around the split view. */
export function searchedPane(node, said, { placement, into, inset, makes }) {
  const isHere = ({ arguments: given }) => isNode(given.search) && lastName(given.search.arguments?.placement) === placement;
  const found = said.find(isHere);
  const view = found && own(node.arguments, into);
  if (!isNode(view)) return { node, said };
  const { search, ...others } = found.arguments;
  const { placement: _read, toolbarRole: _role, ...given } = search.arguments;
  const field = { ...search, arguments: { ...given, ...makes } };
  const rest = said.filter((one) => one !== found);
  return {
    node: { ...node, arguments: { ...node.arguments, [into]: between(view, { top: [field], inset }) } },
    said: Object.keys(others).length ? [...rest, { ...found, arguments: others }] : rest,
  };
}

/** The one column that a split view shows where it is narrow. Which one is on top depends on where
 * the person went, so without the application's word (`column`) the view stays open. A view that
 * the application made for this width stands `instead` of all of them, and a pane `beside` the
 * columns becomes a sheet there. */
export function column(found, width, { rule, given }) {
  if (lastName(width) !== "compact") return;
  const name = lastName(given[rule.column]);
  const view = own(given, rule.instead) ?? (rule.among.includes(name) ? own(given, name) : undefined);
  if (view === undefined || given[rule.beside] !== undefined) return false;
  found.slots.content = [view].flat();
}
