// The items of a menu that an app bar of Android shows: as buttons, as the view that the app gives
// an item, or in the menu of the button at the end. `actionItems` of rules/input/content names the
// arguments and the parts. How many of the items that ask for room get it follows from the laid-out
// bar, so the caller gives that number.
import { returned } from "./callback-results.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => name?.split(".").at(-1);
const isView = (value) => typeof value?.type === "string";
const without = (object, names) => Object.fromEntries(Object.entries(object ?? {}).filter(([name]) => !names.includes(name)));
const isCount = (value) => Number.isInteger(value) && value >= 0;

const flagsOf = (value) => (value === undefined ? ["never"] : String(value).split("|").map((flag) => lastName(flag.trim())));

/** The items of a menu: a list of them, or an element that holds them. */
function itemsIn(menu) {
  if (Array.isArray(menu)) return menu;
  return isView(menu) ? (menu.children ?? []) : undefined;
}

/** The items that stand in the bar themselves, and those of its menu. */
function sorted(items, count, names) {
  const wants = (item, flag) => flagsOf(own(item.arguments, names.place)).includes(flag);
  const asking = items.filter((item) => wants(item, "ifRoom") && !wants(item, "always"));
  if (asking.length && !isCount(count)) return;
  const shown = new Set([...items.filter((item) => wants(item, "always")), ...asking.slice(0, count)]);
  return { shown: items.filter((item) => shown.has(item)), hidden: items.filter((item) => !shown.has(item)) };
}

/** An item in the bar: the view that the app gives it, or a button with its icon or its title. */
function actionOf(item, { names, action }) {
  const given = item.arguments ?? {};
  const flags = flagsOf(given[names.place]);
  const views = names.views.map((name) => own(given, name)).filter((value) => value != null);
  if (views.length && !flags.includes("collapseActionView")) {
    const view = returned(views[0]);
    return isView(view) ? { ...view, location: view.location ?? item.location } : { type: item.type, location: item.location, unknown: `The view of ${item.type} is not among the facts` };
  }
  const hasText = flags.includes("withText") && own(given, names.icon) !== undefined;
  // A narrow bar leaves the text of an item with an icon out.
  const unknown = hasText && given[names.roomForText] === undefined ? `Whether the bar has room for the text of ${item.type} is not known` : undefined;
  const title = own(given, names.condensed) ?? own(given, names.title);
  const isAlone = own(given, names.icon) === undefined || (hasText && given[names.roomForText] === true);
  const rest = without(given, [names.place, names.condensed, names.title, names.roomForText, names.order, ...names.views]);
  return { ...item, type: action, arguments: { ...rest, ...(isAlone && title !== undefined && { [names.title]: title }) }, ...(unknown && { unknown }) };
}

/** An item in the menu, which shows its whole title and no icon. */
const entryOf = (item, { names }) => ({ ...item, arguments: without(item.arguments, [names.place, names.condensed, names.icon, names.roomForText, names.order, ...names.views]) });

/** The bar with the items that it shows, and with the button of its menu for the others. */
export function withActionItems(rules, node) {
  const bar = own(rules?.bars, lastName(node.type));
  if (!bar) return node;
  const args = node.arguments ?? {};
  const menu = own(args, bar.menu) ?? (bar.fromChildren ? node.children : undefined);
  const all = itemsIn(menu)?.filter((item) => isView(item));
  if (!all?.some((item) => lastName(item.type) === rules.itemClass)) return node;
  const { names } = rules;
  const orderOf = (item) => own(item.arguments, names.order) ?? 0;
  const items = all.filter((item) => own(item.arguments, names.visible) !== false).toSorted((a, b) => orderOf(a) - orderOf(b));
  const rest = { ...node, arguments: without(args, [bar.menu, rules.count, rules.isOpen]) };
  if (bar.fromChildren) rest.children = [];
  const found = sorted(items, own(args, rules.count), names);
  if (!found) return { ...rest, unknown: `How many items ${node.type} has room for is not known (${rules.count})` };
  const more = found.hidden.length ? [{ type: rules.more, location: node.location, arguments: { [rules.entries]: found.hidden.map((item) => entryOf(item, rules)), ...(args[rules.isOpen] === true && { [rules.isOpen]: true }) } }] : [];
  const shown = [...found.shown.map((item) => actionOf(item, rules)), ...more];
  return bar.fromChildren ? { ...rest, children: shown } : { ...rest, arguments: { ...rest.arguments, [bar.gives]: shown } };
}
