// The rows of Compose that show only the items that fit, and an indicator for the others: the
// rows in a bar, the group of buttons and the flow layouts. How many items fit is a fact of the
// laid-out screen, which the app's most items can decide alone. `overflow` of rules/input/content
// says what each row calls its parts, and what an item becomes in the menu of the indicator.
import { returned } from "./callback-results.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => name?.split(".").at(-1);
const without = (object, names) => Object.fromEntries(Object.entries(object ?? {}).filter(([name]) => !names.includes(name)));
const viewsIn = (value) => [returned(value) ?? []].flat(Infinity);
const isCount = (value) => Number.isInteger(value) && value >= 0;

/** The node with other items, wherever its own stand. */
function withItems(node, name, items) {
  if (own(node.arguments, name) === undefined) return { ...node, children: items };
  return { ...node, arguments: { ...node.arguments, [name]: items } };
}

const itemsOf = (node, name) => viewsIn(own(node.arguments, name) ?? node.children);

/** What an item that does not fit is in the menu. */
function entryOf(item, { entry, entries, custom }) {
  const names = own(entries, lastName(item.type));
  const given = item.arguments ?? {};
  if (!names) {
    const views = own(given, custom);
    return views === undefined ? [{ type: item.type, location: item.location, unknown: `What ${item.type} shows in the menu is not known` }] : viewsIn(views);
  }
  const { text, ...others } = names;
  const more = Object.entries(others).filter(([, from]) => own(given, from) !== undefined).map(([to, from]) => [to, given[from]]);
  const label = { type: "Text", arguments: { text: given[text] } };
  return [{ type: entry, location: item.location, arguments: { text: label, ...Object.fromEntries(more) } }];
}

const isShowing = (state, names) => names.map((name) => own(state?.arguments, name)).find((value) => value !== undefined) === true;

/** The number of items that a row shows of `all`, as far as the facts say it. The most items of
 * a row count the indicator too. */
function shownOf({ most, count }, given, all) {
  const [limit, fits] = [own(given, most), own(given, count)];
  const allowed = isCount(limit) && limit > 0 && all > limit ? limit - 1 : all;
  return { shown: Math.min(allowed, isCount(fits) ? fits : all), strange: [limit, fits].some((value) => value !== undefined && !isCount(value)) };
}

/** A row with the items that fit, and the indicator with its menu for the others. */
function row(node, rule, { menu }) {
  const given = node.arguments ?? {};
  const items = itemsOf(node, rule.items);
  const { shown, strange } = shownOf(rule, given, items.length);
  const rest = { ...node, arguments: without(given, [rule.most, rule.count, rule.indicator, menu.state]) };
  if (strange) return { ...rest, unknown: `How many items ${node.type} shows is not a number` };
  const indicator = viewsIn(given[rule.indicator] ?? { type: rule.usual, arguments: {} });
  const state = indicator.map((view) => own(view.arguments, menu.state)).find(Boolean) ?? given[menu.state];
  const opened = isShowing(state, menu.showing);
  if (shown === items.length) return opened ? { ...rest, unknown: `The menu of ${node.type} is open, and the facts do not include how many items fit` } : rest;
  if (!opened) return withItems(rest, rule.items, [...items.slice(0, shown), ...indicator]);
  const entries = items.slice(shown).flatMap((item) => entryOf(item, { ...menu, entries: rule.entries }));
  const list = { type: menu.type, location: node.location, arguments: { expanded: true, content: entries } };
  return withItems(rest, rule.items, [...items.slice(0, shown), { type: "Box", location: node.location, children: [...indicator, list] }]);
}

/** The argument of a flow layout, among those of the call or in its facts, which hold each as a `value`. */
const inFlow = (node, name) => own(node.arguments, name) ?? (node.facts ?? []).map(({ value }) => own(value, name)?.value).find((value) => value !== undefined);

function withoutInFlow(node, names) {
  const facts = node.facts?.map((fact) => ({ ...fact, value: without(fact.value, names) }));
  return { ...node, arguments: without(node.arguments, names), ...(facts && { facts }) };
}

/** A flow layout with an indicator after the last item that fits, or after all of them. */
function flow(node, rule) {
  const overflow = inFlow(node, rule.argument);
  const kind = own(rule.kinds, lastName(overflow?.type));
  if (!kind) return node;
  const given = overflow.arguments ?? {};
  const items = itemsOf(node, rule.items);
  const rest = withoutInFlow(node, [rule.argument, rule.most, rule.all]);
  const shown = given[rule.count];
  if (!isCount(shown)) return { ...rest, unknown: `How many items of ${node.type} fit is not known` };
  const all = given[rule.total] ?? inFlow(node, rule.all) ?? items.length;
  if (shown < all) return withItems(rest, rule.items, [...items.slice(0, shown), ...viewsIn(given[kind.more])]);
  if (!kind.less) return rest;
  // The least size from which the layout offers to show less again needs its lines.
  const [least] = Object.entries(kind.least).find(([name, usual]) => (own(given, name)?.value ?? own(given, name) ?? usual) !== usual) ?? [];
  if (least) return { ...rest, unknown: `Whether ${node.type} reaches its ${least} is not known` };
  return withItems(rest, rule.items, [...items, ...viewsIn(given[kind.less])]);
}

/** The node with the items that it shows. */
export function withOverflow(rules, node) {
  const name = lastName(node.type);
  const rule = own(rules?.rows, name);
  if (rule) return row(node, rule, rules);
  return rules?.flows.types.includes(name) ? flow(node, rules.flows) : node;
}
