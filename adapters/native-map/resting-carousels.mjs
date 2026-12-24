// The carousels of Compose at rest: each item on show in a box of the length that its place gives
// it, with the whole item in the middle of the box, cut at its sides. How long the items are
// depends on the room of the carousel, which only its layout knows: `laidOut` of the widget.
// `carousels` of rules/input/content has the names.
import { returned } from "./callback-results.mjs";
import { restingItems } from "./keylines.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => (typeof name === "string" ? name.split(".").at(-1) : undefined);
const px = (value) => ({ kind: "length", value, unit: "px" });
const word = (value) => ({ kind: "keyword", value });
const RIGID = ["shrink", { kind: "number", value: 0 }];

/** A length in dp, `usual` when the application gives none, or NaN for something else. */
function dpOf(value, usual) {
  if (value === undefined || value === null || lastName(value) === "Unspecified") return usual;
  if (typeof value === "number") return value;
  return value.unit === "dp" ? value.value : NaN;
}

/** The padding before the first item and after the last one. */
function paddingOf(value, names) {
  const given = value?.arguments ?? value;
  if (given === undefined || typeof given !== "object" || given.unit) return { start: dpOf(given, 0), end: dpOf(given, 0) };
  const side = (list) => dpOf(list.map((name) => own(given, name)).find((one) => one !== undefined), 0);
  return { start: side(names.start), end: side(names.end) };
}

/** What decides the lengths, or why it is not known. */
function restOf(rules, rule, node) {
  const given = node.arguments ?? {};
  const said = own(given, rules.state)?.arguments ?? {};
  const views = returned(own(given, rules.items));
  if (!Array.isArray(views)) return { unknown: `What the code in ${rules.items} of ${lastName(node.type)} returns for its items is not known` };
  const name = lastName(node.type);
  const between = Object.keys(said).find((one) => one !== rules.count && !rules.current.includes(one) && said[one] !== 0);
  if (between) return { views, unknown: `${name} stands between two items, and only one at rest is converted` };
  const [least, most] = rules.small.map(({ argument, usual }) => dpOf(own(given, argument), usual));
  const facts = {
    room: node.laidOut?.width,
    gap: dpOf(own(given, rules.gap), 0),
    wish: dpOf(own(given, rule.wish)),
    least,
    most,
    count: returned(own(said, rules.count)) ?? views.length,
    current: rules.current.map((name) => own(said, name)).find((value) => value !== undefined) ?? 0,
    padding: paddingOf(own(given, rules.padding), rules.sides),
  };
  if (!(facts.room > 0)) return { views, unknown: `The items of ${name} share its width, and the facts do not include it` };
  const strange = Object.entries({ ...facts, ...facts.padding, padding: 0, wish: facts.wish ?? 0 }).find(([, value]) => !Number.isFinite(value));
  if (strange || (rule.needsWish && facts.wish === undefined)) return { views, unknown: `The items of ${name} have no known ${strange?.[0] ?? rule.wish}` };
  return { views, facts };
}

const itemBox = (views, length, whole) => ({
  type: "carousel item",
  declares: [["display", word("flex")], ["justifyContent", word("center")], ["overflowX", word("hidden")], ["overflowY", word("hidden")], ["width", px(length)], RIGID],
  children: [{ type: "carousel item content", declares: [["display", word("flex")], ["direction", word("overlay")], ["width", px(whole)], RIGID], children: [views ?? []].flat(Infinity) }],
});

/** The carousel with the items that it shows while it rests at the item that its state names. */
export function withRestingCarousel(rules, node) {
  const rule = own(rules?.views, lastName(node.type));
  if (!rule || node.control) return node;
  const read = [rules.state, rules.items, rules.gap, rules.padding, rule.wish, ...rules.small.map(({ argument }) => argument), ...rules.silent];
  const others = Object.fromEntries(Object.entries(node.arguments ?? {}).filter(([name]) => !read.includes(name)));
  const { unknown, views, facts } = restOf(rules, rule, node);
  const rest = { ...node, arguments: others };
  if (unknown) return { ...rest, unknown, ...(views && { content: views.flat(Infinity) }) };
  if (!views.length) return rest;
  const { first, lengths, whole, isAtEnd, padding } = restingItems(rule.form, facts);
  const declares = [["gap", px(facts.gap)], ["paddingStart", px(padding.start)], ["paddingEnd", px(padding.end)], ["justifyContent", word(isAtEnd ? "end" : "start")]];
  return { ...rest, arguments: { ...others, resting: true }, declares: [...(node.declares ?? []), ...declares], content: lengths.map((length, at) => itemBox(views[first + at], length, whole)) };
}
