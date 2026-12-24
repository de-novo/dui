// Where a lazy list, a grid or a pager of Compose starts. Its state object names an item and how
// far that item has gone past the start: a list in pixels of the screen, a pager as a share of a
// page. `states` of `lazyItems` in rules/input/content says how each class calls them.
import { returned } from "./callback-results.mjs";
import { sixDecimals } from "./rounding.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => name?.split(".").at(-1);
const px = (value) => ({ kind: "length", value: sixDecimals(value), unit: "px" });
const percent = (value) => ({ kind: "length", value: sixDecimals(value), unit: "percent" });
const first = (given, names) => names.map((name) => own(given, name)).find((value) => value !== undefined);

const EDGES = {
  column: { offset: "initialScrollOffsetY", edge: "top", across: "left", padding: ["paddingTop", "scrollPaddingTop"] },
  row: { offset: "initialScrollOffsetX", edge: "left", across: "top", padding: ["paddingStart", "scrollPaddingLeft"] },
};

const TARGET = ["initialScrollTarget", "nearest"];

/** What the state object says, or `unknown` with the reason. `isFirst`: the item is the one the
 * list began with, not one it was scrolled to. */
function positionIn({ type, arguments: given = {} }, { now, begin, count, silent }, density) {
  const names = [now, begin].flatMap((names) => Object.values(names).flat());
  const strange = Object.keys(given).find((name) => !names.includes(name) && name !== count && !silent.includes(name));
  if (strange) return { unknown: `The argument ${strange} of ${type} is not converted` };
  const [index, offset, share] = ["index", "offset", "share"].map((name) => first(given, now[name] ?? []) ?? first(given, begin[name] ?? []) ?? 0);
  if (!Number.isInteger(index) || index < 0 || ![offset, share].every(Number.isFinite)) return { unknown: `The position in ${type} is not one item and its distance` };
  if (offset && !(density > 0)) return { unknown: `${type} counts in pixels of the screen, and the surroundings do not include its density` };
  return { index, share, offset: offset ? offset / density : 0, isFirst: first(given, now.index) === undefined };
}

/** The container without its state object, and with `start`, the place that it names. */
export function withStart(rules, node) {
  const container = own(rules?.containers, lastName(node.type));
  const state = own(node.arguments, rules?.states.argument);
  if (!container || !rules.states.classes.includes(lastName(state?.type))) return node;
  const { [rules.states.argument]: _, ...others } = node.arguments;
  const { unknown, ...start } = positionIn(state, rules.states, node.environment?.density);
  const rest = { ...node, arguments: others, pageCount: returned(own(state.arguments, rules.states.count)) };
  if (unknown) return { ...rest, unknown };
  // The first item starts where the content does, so only the distance counts.
  const { offset } = EDGES[container.axis];
  if (start.index || start.share) return { ...rest, start };
  return start.offset > 0 ? { ...rest, declares: [...(node.declares ?? []), [offset, px(start.offset)]] } : rest;
}

/** Why a grid with lanes cannot start at this item: its lanes come from the items before it. */
function lanesUnknown({ index, offset, isFirst }) {
  if (index && !isFirst) return "The grid keeps the lanes of the items it has shown, and the facts do not include them";
  if (index && offset < 0) return "The grid shows items before the one it starts at, and the facts do not include their lanes";
}

/** The item with a place in it, or before it, that no box of the app starts at. */
function withMark(item, { edge, across }, { start, spacing }) {
  const place = start.offset ? px(start.offset) : percent(start.share * 100);
  const more = start.share && spacing ? [[edge === "top" ? "marginTop" : "marginStart", px(start.share * spacing)]] : [];
  const mark = { type: "scroll start", declares: [["position", "absolute"], [edge, place], [across, px(0)], ...more, TARGET] };
  return { ...item, declares: [...item.declares, ["position", "relative"]], children: [...item.children, mark] };
}

/** The items, of which the one that the list starts at says so. Beyond the last item a list
 * starts at that one. `make` puts an item into a box, and `spacing` is the space after each. */
export function startedAt(items, start, { axis, lanes }, { make, spacing = 0 }) {
  if (!start || !items.length) return items;
  const last = Math.min(start.index, items.length - 1);
  if (items.slice(0, last + 1).some(({ unknown }) => unknown)) return items;
  const unknown = lanes && lanesUnknown(start);
  if (unknown) return [{ type: "scroll start", unknown }, ...items];
  // The lanes of a grid that begins with a later item are filled from that item on.
  const [shown, index] = lanes ? [items.slice(last), 0] : [items, last];
  if (last === start.index && (start.offset || start.share)) return shown.with(index, withMark(make(shown[index]), EDGES[axis], { start, spacing }));
  const item = typeof shown[index] === "string" ? make(shown[index]) : shown[index];
  return shown.with(index, { ...item, declares: [...(item.declares ?? []), TARGET] });
}

/** The space before the first item, which a scrolled list leaves before the one it starts at. */
export function startPadding(node, rules, style) {
  const container = node.start && own(rules?.containers, lastName(node.type));
  if (!container) return [];
  const [padding, scroll] = EDGES[container.axis].padding;
  const found = style.findLast(({ property }) => property === padding);
  return found ? [{ ...found, property: scroll }] : [];
}
