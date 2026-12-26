// The parts that a bar of Flutter takes from the route it is on: the way back, the menu of a
// drawer and the title. The app says which pages lie below; without that the parts stay open.
// `routeBars` of rules/input/content names the routes, the bars and their arguments.
import { plan } from "./control-resolution.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const without = (args, names) => Object.fromEntries(Object.entries(args ?? {}).filter(([name]) => !names.includes(name)));

const FACTS = ["canPop", "isFirst", "title", "previousTitle", "fullscreenDialog"];

/** What a route hands down to the bars in it. */
function routeFacts({ canPop, isFirst, title, previousTitle, fullscreenDialog }, route) {
  const flags = plan("route", { canPop, isFirst, fullscreenDialog, route });
  return { isPage: flags.isPage, isTitled: flags.isTitled, canPop: flags.canPop, title, previousTitle, isDialog: flags.isDialog };
}

/** The page on top of a navigator, which knows the one below. */
function topPage(pages, rules, nameOf) {
  const [below, top] = [undefined, ...pages].slice(-2);
  const isTitled = below && own(rules.routes, nameOf(below.type, rules.routes))?.isTitled;
  const known = { canPop: pages.length > 1, previousTitle: (isTitled && below.arguments?.title) || null };
  return { ...top, arguments: { ...known, ...top.arguments } };
}

/** The widget with what it hands down to the bars in it: the facts of a route, or the drawers of a
 * page. A navigator has the page on top as its child. */
export function withRoute(rules, node, nameOf) {
  if (!rules) return node;
  const pagesIn = own(rules.stacks, nameOf(node.type, rules.stacks));
  const pages = own(node.arguments, pagesIn);
  if (Array.isArray(pages) && pages.length && pages.every(isNode))
    return { ...node, arguments: without(node.arguments, [pagesIn]), children: [topPage(pages, rules, nameOf), ...(node.children ?? [])] };
  const route = own(rules.routes, nameOf(node.type, rules.routes));
  if (route) {
    const environment = { ...node.environment, route: routeFacts(node.arguments ?? {}, route), ...(route.isSheet && { isInSheet: true }) };
    return { ...node, arguments: without(node.arguments, FACTS), environment };
  }
  if (rules.resting.some((one) => nameOf(node.type, { [one]: true }) === one)) return { ...node, environment: { ...node.environment, isResting: true } };
  const drawers = own(rules.scaffolds, nameOf(node.type, rules.scaffolds));
  if (!drawers) return node;
  const has = Object.fromEntries(Object.entries(drawers).map(([name, argument]) => [name, own(node.arguments, argument) != null]));
  return { ...node, environment: { ...node.environment, drawers: has } };
}

// Keep title widgets, arguments and callback results by reference. In particular
// an explicitly absent argument still has an insertion position if it is filled.
export function withImpliedParts(rules, node, nameOf) {
  const bar = own(rules?.bars, nameOf(node.type, rules?.bars));
  if (!bar) return node;
  const { environment = {}, arguments: args = {}, speaker } = node;
  const { drawers, route, isResting, isInSheet, orientation } = environment;
  const handles = [];
  const keep = (value) => value == null || typeof value === "boolean" ? value : { ref: handles.push(value) - 1 };
  const read = (value) => {
    if (value?.cancel) {
      const { type, variant, word } = bar.cancel;
      return { type, gives: { variant }, arguments: { child: speaker.say(word) } };
    }
    return value?.ref === undefined ? value : handles[value.ref];
  };
  const planned = plan("bar", {
    type: node.type, bar, orientation: String(orientation), resting: !!isResting, sheet: !!isInSheet,
    drawer: !!drawers?.drawer, endDrawer: !!drawers?.endDrawer, actions: !!args.actions?.length, askedTitle: !!args[bar.title?.[1]],
    route: route && { canPop: route.canPop === undefined ? undefined : !!route.canPop, isDialog: !!route.isDialog, isPage: !!route.isPage,
      isTitled: !!route.isTitled, title: keep(route.title), previousTitle: keep(route.previousTitle) },
    args: Object.fromEntries(Object.entries(args).map(([key, value]) => [key, keep(value) ?? null])),
  });
  const numbers = { ...node.gives?.numbers, ...planned.numbers };
  const unknown = node.unknown || planned.unknown;
  const known = Object.entries(planned.arguments).filter(([key, value]) => value !== null || args[key] !== undefined);
  const given = Object.fromEntries(known.map(([key, value]) => [key, read(value)]));
  const gives = Object.keys(numbers).length ? { gives: { ...node.gives, numbers } } : {};
  return { ...node, ...(planned.type && { type: planned.type }), ...(unknown ? { unknown } : {}), ...gives, arguments: given };
}
