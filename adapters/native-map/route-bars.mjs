// The parts that a bar of Flutter takes from the route it is on: the way back, the menu of a
// drawer and the title. The app says which pages lie below; without that the parts stay open.
// `routeBars` of rules/input/content names the routes, the bars and their arguments.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isGiven = (value) => value !== undefined && value !== null;
const without = (args, names) => Object.fromEntries(Object.entries(args ?? {}).filter(([name]) => !names.includes(name)));

const FACTS = ["canPop", "isFirst", "title", "previousTitle", "fullscreenDialog"];

/** What a route hands down to the bars in it. */
function routeFacts({ canPop, isFirst, title, previousTitle, fullscreenDialog }, { isPage = false, isTitled = false }) {
  const isAbove = canPop ?? (typeof isFirst === "boolean" ? !isFirst : undefined);
  return { isPage, isTitled, canPop: isAbove, title, previousTitle, isDialog: fullscreenDialog === true };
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
  const has = Object.fromEntries(Object.entries(drawers).map(([name, argument]) => [name, isGiven(own(node.arguments, argument))]));
  return { ...node, environment: { ...node.environment, drawers: has } };
}

// The back arrow of Cupertino has its own room at the start; a widget of the app gets that of the bar.
const IMPLIED = { numbers: { "implied-back": 1 } };

/** The part at the start of a bar, or why it is not known. */
function impliedLeading({ type, arguments: args }, { leading: flag, below, parts, cancel }, { route, drawers = {}, isInSheet }, speaker) {
  if (drawers.drawer && parts.drawer) return { leading: { type: parts.drawer } };
  if (route?.canPop === undefined) {
    const isAsked = route || args[flag] === true;
    if (isGiven(args[below])) return IMPLIED;
    return isAsked ? { unknown: `${type} shows a way back when a page lies below it, and the facts do not include that` } : {};
  }
  if (!route.canPop) return { [below]: undefined };
  if (cancel) {
    if (route.isDialog && route.isPage) return { [below]: undefined, leading: { type: cancel.type, gives: { variant: cancel.variant }, arguments: { child: speaker.say(cancel.word) } } };
    if (isInSheet) return { [below]: undefined };
    if (isGiven(args[below])) return IMPLIED;
    if (route.isTitled && route.previousTitle === undefined) return { ...IMPLIED, leading: { type: parts.back }, unknown: `${type} shows the title of the page below it, and the facts do not include that` };
    return { ...IMPLIED, ...(isGiven(route.previousTitle) && route.isTitled ? { [below]: route.previousTitle } : { leading: { type: parts.back } }) };
  }
  return { leading: { type: route.isDialog ? parts.close : parts.back } };
}

function impliedTitle({ type, arguments: args }, [name, flag], { route }) {
  if (isGiven(args[name]) || args[flag] === false) return {};
  if (route) return route.isTitled && isGiven(route.title) ? { [name]: route.title } : {};
  return args[flag] ? { unknown: `${type} shows the title of its route, and the facts do not include that` } : {};
}

/** A bar whose large title shows in portrait only: in landscape it is the small one, with that
 * title in the middle when it has none there. */
function atOrientation({ collapses }, node, { orientation }) {
  if (!collapses || String(orientation).split(".").at(-1) !== collapses.in) return node;
  const { [collapses.from]: large, ...rest } = node.arguments;
  const title = rest[collapses.to] ?? large;
  return { ...node, type: collapses.type, arguments: { ...rest, ...(isGiven(title) && { [collapses.to]: title }) } };
}

/** A bar with the parts that it takes from its place. What the app gives stands instead of them. */
export function withImpliedParts(rules, node, nameOf) {
  const bar = own(rules?.bars, nameOf(node.type, rules?.bars));
  if (!bar) return node;
  const { environment = {}, speaker } = node;
  const args = { ...node.arguments };
  const [titled, titleFlag] = bar.title ?? [];
  const found = [];
  if (isGiven(args.leading) || args[bar.leading] === false) found.push({ [bar.below]: undefined });
  else found.push(impliedLeading({ ...node, arguments: args }, bar, environment, speaker));
  if (titled) found.push(impliedTitle({ ...node, arguments: args }, bar.title, environment));
  if (bar.actions && !args.actions?.length && args[bar.actions] !== false && environment.drawers?.endDrawer) found.push({ actions: [{ type: bar.parts.endDrawer }] });
  const unknown = [node.unknown, ...found.map((one) => one.unknown)].find(Boolean);
  if (environment.isResting && bar.rests && args[bar.rests] !== false) found.push({ numbers: { resting: 1 } });
  const numbers = Object.assign({}, node.gives?.numbers, ...found.map((one) => one.numbers));
  const given = Object.assign(args, ...found.map((one) => ({ ...one, unknown: undefined, numbers: undefined })));
  const read = [bar.leading, bar.actions, bar.rests, titleFlag];
  const known = Object.entries(given).filter(([name, value]) => value !== undefined && !read.includes(name));
  const gives = Object.keys(numbers).length ? { gives: { ...node.gives, numbers } } : {};
  return atOrientation(bar, { ...node, ...(unknown ? { unknown } : {}), ...gives, arguments: Object.fromEntries(known) }, environment);
}
