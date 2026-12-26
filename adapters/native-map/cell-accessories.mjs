// The accessories of a list cell of UIKit. The cell sorts those of the system itself, whatever
// order the application lists them in, and puts a view of the application where its placement
// says: beside the content without a word for it, or before or after another accessory. The order
// was measured with UIKit on Mac Catalyst 26.5 and stands in rules/input/content.v1.json.
import { plan } from "./control-resolution.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const argumentsOf = (value) => (isNode(value) ? (value.arguments ?? {}) : {});
/** `position` of `UIKit.UICellAccessory.Placement.position(before:)`. */
const wordOf = (value) => (isNode(value) ? value.type : value)?.split("(")[0].split(".").at(-1);

const CUSTOM = "customView";
const isCustom = (item) => isNode(item) && wordOf(item) === CUSTOM;

function position(at) {
  if (!isNode(at) || wordOf(at) !== "position") return at === undefined || Number.isInteger(at) ? at : null;
  const [[label, other] = []] = Object.entries(argumentsOf(at));
  return { label, other: wordOf(other) };
}

/** A view of the application without its placement, which decides when it shows. */
function placed(item) {
  const { configuration, ...others } = argumentsOf(item);
  const { placement, ...rest } = argumentsOf(configuration);
  const { displayed, at } = argumentsOf(placement);
  const view = { ...item, arguments: { ...others, configuration: { ...configuration, arguments: rest }, ...(displayed === undefined ? {} : { displayed }) } };
  return { view, side: wordOf(placement), at };
}

/** Fills both sides of the cell, each in the slot of its name or the one that the rule has `in` its place. */
export function accessories(found, value, { rule: { accessories: sides, in: slots = {} } }) {
  if (!Array.isArray(value) || !value.every(isNode)) return false;
  const views = value.map((item) => isCustom(item) ? placed(item) : undefined);
  const items = value.map((item, i) => {
    const view = views[i];
    if (view) return { custom: view.side ?? null, at: position(view.at) };
    return { name: wordOf(item), header: wordOf(argumentsOf(argumentsOf(item).options).style) === "header" };
  });
  const result = plan("accessories", { sides, slots, items });
  if (!result) return false;
  for (const [slot, order] of Object.entries(result)) (found.slots[slot] ??= []).push(...order.map((i) => views[i]?.view ?? value[i]));
}
