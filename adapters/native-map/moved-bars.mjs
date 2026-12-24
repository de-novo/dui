// The bars of Compose after the page has scrolled under them. The state in their scroll behavior
// counts in pixels of the screen how far the bar has moved and how far the content has gone.
// `movedBars` of rules/input/content says what each bar does then: it gets lower, it leaves its
// second row, it lies lower than its room, it leaves its room at the top, or it slides out of the
// screen.
import { sixDecimals } from "./rounding.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => name?.split(".").at(-1);
const first = (given, names) => names.map((name) => own(given, name)).find((value) => value !== undefined);
const clamp = (value, low, high) => Math.min(Math.max(value, low), high);
const dp = (value) => ({ value: sixDecimals(value) + 0, unit: "px" });
const px = (value) => ({ kind: "length", ...dp(value) });

/** A bar has the color of a scrolled page from this share of its height on. */
const UNDER = 0.01;

const MIDDLE = "CenterHorizontally";

const isDp = (value) => Number.isFinite(value?.value) && (value.unit ?? "dp") === "dp";

/** The numbers of the state object, or why they are not known. */
function positionIn({ type, arguments: given = {} }, names) {
  const strange = Object.keys(given).find((name) => !Object.values(names).flat().includes(name));
  if (strange) return { unknown: `The argument ${strange} of ${type} is not converted` };
  const [moved, limit, gone, share] = ["moved", "limit", "gone", "share"].map((name) => first(given, names[name]));
  if (![moved, limit, gone, share].every((value) => value === undefined || Number.isFinite(value))) return { unknown: `The position in ${type} is not a number` };
  return { moved: moved ?? 0, limit, gone: gone ?? 0, share };
}

const noDensity = (node) => ({ ...node, unknown: `The bar ${lastName(node.type)} counts in pixels of the screen, and the surroundings do not include its density` });

const noHeight = (node) => ({ ...node, unknown: `The height of the bar ${lastName(node.type)} is not a length in dp` });

/** The height that the app gives in dp, or the one of the class. */
function heightOf(node, name, usual) {
  const value = own(node.arguments, name);
  return value === undefined ? usual : isDp(value) ? value.value : undefined;
}

const withNumber = (node, name) => ({ ...node, gives: { ...node.gives, numbers: { ...node.gives?.numbers, [name]: 1 } } });

/** The node as a page that has scrolled under it leaves it. */
const scrolled = (node) => withNumber(node, "scrolled");

/** The node with a height in dp instead of the least one of its look. */
const asHigh = (node, height) => ({ ...node, declares: [...(node.declares ?? []), ["height", px(Math.max(height, 0))], ["minHeight", px(0)]] });

/** The bar with the search bar in it, both as a page that has scrolled under them leaves them. */
function scrolledWith(node, inside) {
  const view = own(node.arguments, inside);
  return scrolled(view ? { ...node, arguments: { ...node.arguments, [inside]: scrolled(view) } } : node);
}

/** A top bar with the height and the place of the title that the app gives. */
function asGiven(node, { does }) {
  if (!["lower", "rows"].includes(does)) return node;
  const { expandedHeight, titleHorizontalAlignment, ...others } = node.arguments ?? {};
  const place = lastName(typeof titleHorizontalAlignment === "string" ? titleHorizontalAlignment : undefined);
  const open = { ...others, ...(expandedHeight !== undefined && !isDp(expandedHeight) && { expandedHeight }), ...(titleHorizontalAlignment !== undefined && !["Start", MIDDLE].includes(place) && { titleHorizontalAlignment }) };
  const sized = isDp(expandedHeight) ? asHigh(node, expandedHeight.value) : node;
  const gives = does === "rows" ? withNumber(sized, "centered") : { ...sized, gives: { ...sized.gives, variant: "centered" } };
  return { ...(place === MIDDLE ? gives : sized), arguments: open };
}

const does = {
  /** A bar with one row gets lower, with its content in the middle, and has another color as
   * soon as the page lies under it. */
  lower(node, { moved, gone }, { height: usual }, density) {
    if (!moved && !gone) return node;
    if (!density) return noDensity(node);
    const height = heightOf(node, "expandedHeight", usual);
    if (height === undefined) return noHeight(node);
    const colored = Math.abs(gone) / (height * density) > UNDER ? scrolled(node) : node;
    if (!moved) return colored;
    const { expandedHeight: _, ...others } = node.arguments;
    const lower = asHigh({ ...colored, arguments: others }, height + moved / density);
    return { ...lower, declares: [...lower.declares, ...["overflowX", "overflowY"].map((name) => [name, { kind: "keyword", value: "hidden" }])] };
  },

  /** A bar with two rows leaves the second one, and is then the bar with one row. */
  rows(node, { moved, limit, share }, { height, collapsed, subtitled, as }, density) {
    const least = heightOf(node, "collapsedHeight", collapsed);
    const most = heightOf(node, "expandedHeight", subtitled && own(node.arguments, "subtitle") ? subtitled : height);
    const way = moved && moved === limit ? 1 : share;
    if (way === undefined && moved && (least === undefined || most === undefined)) return noHeight(node);
    if (way === undefined && moved && !density) return noDensity(node);
    const gone = way ?? (moved ? -moved / density / (most - least) : 0);
    if (gone <= 0) return node;
    if (gone < 1) return { ...node, unknown: `The bar ${lastName(node.type)} is between its two heights, where it does not stay` };
    const { expandedHeight: _expandedHeight, collapsedHeight, ...others } = node.arguments;
    return scrolled({ ...node, type: as, arguments: { ...others, ...(collapsedHeight && { expandedHeight: collapsedHeight }) } });
  },

  /** A bar at the bottom keeps its size and takes less room, so it lies partly below it. */
  below(node, { moved, limit = -Infinity, share }, { height: usual }, density) {
    if (!moved && !share) return node;
    const height = heightOf(node, "expandedHeight", usual);
    if (height === undefined) return noHeight(node);
    if (!density && !share) return noDensity(node);
    const way = share === undefined ? Math.max(moved, limit) / density : -share * height;
    return { ...node, declares: [...(node.declares ?? []), ["marginBottom", px(clamp(way, -height, 0))]] };
  },

  /** A bar with a search bar goes up out of its room, which gets as much lower and cuts it. */
  away(node, { moved, limit = -Infinity, gone }, { height, colored, inside }, density) {
    if (!moved && !gone) return node;
    if (!density) return noDensity(node);
    const bar = colored && -gone / (height * density) > UNDER ? scrolledWith(node, inside) : node;
    if (!moved) return bar;
    // Compose moves it by whole pixels of the screen.
    const way = Math.round(Math.max(moved, limit)) / density;
    const cut = { kind: "clipShape", clips: [{ shape: { inset: { top: dp(-way), right: dp(0), bottom: dp(0), left: dp(0) } } }] };
    return { ...bar, declares: [...(bar.declares ?? []), ["marginTop", px(way)], ["clipShape", cut]] };
  },

  /** A floating bar slides to one side of the screen, over its room. */
  out(node, { moved }, { sides }, density, { exitDirection }) {
    if (!moved) return node;
    if (!density) return noDensity(node);
    const [axis, sign] = own(sides, lastName(exitDirection)) ?? [];
    if (!axis) return { ...node, unknown: `The side to which ${lastName(node.type)} leaves is not known` };
    const { layoutDirection } = node.environment ?? {};
    if (axis === "x" && !layoutDirection) return { ...node, unknown: `The side to which ${lastName(node.type)} leaves needs the layout direction, and the surroundings do not include it` };
    const way = axis === "x" && layoutDirection === "rtl" ? -sign : sign;
    return { ...node, slides: { x: px(0), y: px(0), [axis]: px((way * moved) / density) } };
  },
};

/** The bar where the state of its scroll behavior puts it, as high as the app makes it. */
export function withMovedBar(rules, node) {
  const ruleOf = ({ type }) => own(rules?.bars, lastName(type));
  if (!ruleOf(node)) return node;
  const moved = moveBar(rules, ruleOf(node), node);
  return asGiven(moved, ruleOf(moved));
}

function moveBar(rules, bar, node) {
  const behavior = own(node.arguments, rules.argument);
  if (!behavior || typeof behavior !== "object") return node;
  const { [rules.argument]: _, ...others } = node.arguments;
  const rest = { ...node, arguments: others };
  const given = behavior.arguments ?? {};
  const statesOf = (one) => rules.states.find(({ classes }) => classes.includes(lastName(one?.type)));
  // A behavior can also have the numbers of its state itself.
  const state = first(given, rules.holders) ?? (statesOf(behavior) && behavior);
  if (state === undefined) return rest;
  const { classes, ...names } = statesOf(state) ?? {};
  if (!classes) return { ...rest, unknown: `The state of the scroll behavior of ${node.type} is not known` };
  const position = positionIn(state, names);
  if (position.unknown) return { ...rest, unknown: position.unknown };
  return does[bar.does](rest, position, bar, node.environment?.density, given);
}

/** The place of a floating bar that has slid, together with what the app itself moves. */
export function slidDeclarations({ slides }, style) {
  if (!slides) return [];
  const { x, y } = slides;
  const found = style.findLast(({ property }) => property === "transform");
  const move = { translate: Object.fromEntries(Object.entries({ x, y }).map(([axis, { value, unit }]) => [axis, { value, unit }])) };
  return [["transform", { kind: "transforms", operations: [move, ...(found?.value.operations ?? [])] }]];
}
