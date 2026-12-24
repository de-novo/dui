// The accessories of a list cell of UIKit. The cell sorts those of the system itself, whatever
// order the application lists them in, and puts a view of the application where its placement
// says: beside the content without a word for it, or before or after another accessory. The order
// was measured with UIKit on Mac Catalyst 26.5 and stands in rules/input/content.v1.json.
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const argumentsOf = (value) => (isNode(value) ? (value.arguments ?? {}) : {});
/** `position` of `UIKit.UICellAccessory.Placement.position(before:)`. */
const wordOf = (value) => (isNode(value) ? value.type : value)?.split("(")[0].split(".").at(-1);

const CUSTOM = "customView";
const isCustom = (item) => isNode(item) && wordOf(item) === CUSTOM;

/** The side of an accessory of the system. The arrow of an outline stands at the start only in the
 * style of a cell (measured on an iPhone with iOS 26.5; Mac Catalyst has it there without a style too). */
function sideOf(item, { leading, trailing }) {
  const name = wordOf(item);
  if (leading.includes(name) && trailing.includes(name)) return wordOf(argumentsOf(argumentsOf(item).options).style) === "cell" ? "leading" : "trailing";
  return leading.includes(name) ? "leading" : "trailing";
}

/** The accessories of the system on one side, in the cell's own order. */
function sorted(items, side, sides) {
  const turn = (item) => (sides[side].indexOf(wordOf(item)) + 1 || Infinity);
  return items.filter((item) => sideOf(item, sides) === side).toSorted((a, b) => Math.sign(turn(a) - turn(b)) || 0);
}

/** How many accessories of the system stand before a view. `undefined` for a place that only the
 * application's own code knows. */
function turnOf(at, side, system) {
  if (at === undefined) return side === "leading" ? system.length : 0;
  if (Number.isInteger(at)) return Math.min(Math.max(at, 0), system.length);
  if (!isNode(at) || wordOf(at) !== "position") return;
  const [[label, other] = []] = Object.entries(argumentsOf(at));
  const found = system.findIndex((item) => wordOf(item) === wordOf(other));
  if (label === "before") return Math.max(found, 0);
  return label === "after" ? (found < 0 ? system.length : found + 1) : undefined;
}

/** A view of the application without its placement, which decides when it shows. */
function placed(item) {
  const { configuration, ...others } = argumentsOf(item);
  const { placement, ...rest } = argumentsOf(configuration);
  const { displayed, at } = argumentsOf(placement);
  const view = { ...item, arguments: { ...others, ...(wordOf(placement) === "leading" ? { isLeading: true } : {}), configuration: { ...configuration, arguments: rest }, ...(displayed === undefined ? {} : { displayed }) } };
  return { view, side: wordOf(placement), at };
}

/** Fills both sides of the cell, each in the slot of its name or the one that the rule has `in` its place. */
export function accessories(found, value, { rule: { accessories: sides, in: slots = {} } }) {
  if (!Array.isArray(value) || !value.every(isNode)) return false;
  const views = value.filter(isCustom).map(placed);
  const made = Object.keys(sides).map((side) => {
    const system = sorted(value.filter((item) => !isCustom(item)), side, sides);
    const turns = views.filter((one) => one.side === side).map((one) => ({ ...one, turn: turnOf(one.at, side, system) }));
    const before = (turn) => turns.filter((one) => one.turn === turn).map(({ view }) => view);
    return { side, isKnown: turns.every(({ turn }) => turn !== undefined), items: [...system.flatMap((item, index) => [...before(index), item]), ...before(system.length)] };
  });
  if (!views.every(({ side }) => Object.hasOwn(sides, side)) || !made.every(({ isKnown }) => isKnown)) return false;
  for (const { side, items } of made) if (items.length) (found.slots[slots[side] ?? side] ??= []).push(...items);
}

/** The room that the application keeps for an accessory: a number of points, the one that lines up
 * with the others (`standard` in the rule), or no more than the accessory is wide. */
export function reserves(found, value, { rule }) {
  const word = Number.isFinite(value) ? "custom" : wordOf(value);
  const width = word === "custom" ? (argumentsOf(value)._ ?? value) : rule.reserves[word];
  if (word === "actual") found.numbers["own-width"] = 1;
  else if (Number.isFinite(width) && width >= 0) found.numbers.reserved = width;
  else return false;
}
