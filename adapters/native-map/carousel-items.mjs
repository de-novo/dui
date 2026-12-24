// The lengths of the items of a Material carousel at a scroll position. Items of one length
// shrink at the two edges down to a least length; items with weights share the viewport and
// grow into the place before them while the carousel moves.
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const NEAR = 1e-10;
const round = (value) => Number(value.toFixed(6)) + 0;
const clamp = (value, low, high) => Math.min(Math.max(value, low), high);
const sum = (list) => list.reduce((total, one) => total + one, 0);

/** The first item on screen and how much of it has left, for items of one length. */
function firstOn(offset, length) {
  const at = offset / length;
  const index = Math.abs(at - Math.round(at)) < NEAR ? Math.round(at) : Math.floor(at);
  return { index, gone: offset - index * length };
}

/** `[index, length]` of the items on screen when all have the length `most` in the middle. */
function evenItems({ most, least, offset, viewport }) {
  const { index: first, gone } = firstOn(offset, most);
  const smallest = Math.max(viewport % most, least);
  const last = Math.max(first, Math.ceil((offset + viewport) / most - NEAR) - 1);
  const lengthOf = (index) => {
    if (index === first) return Math.max(most - gone, smallest);
    return index === last ? clamp(offset + viewport - most * index, smallest, most) : most;
  };
  return Array.from({ length: last - first + 1 }, (_, at) => [first + at, lengthOf(first + at)]);
}

/** The same for items that share the viewport by their weights. With `isWhole` the item with
 * the greatest weight is the one the carousel starts with, so the first places stay empty. */
function weightedItems({ weights, least, offset, viewport, isWhole }) {
  const unit = viewport / sum(weights);
  const [lead, greatest, smallest] = [weights[0], Math.max(...weights), Math.min(...weights)].map((weight) => weight * unit);
  const shrunk = clamp(least, 0, smallest);
  const { index, gone } = firstOn(offset, lead);
  const first = isWhole ? index - weights.indexOf(Math.max(...weights)) : index;
  const progress = gone / lead;
  const items = weights.map((weight, at) => {
    if (at === 0) return [first, Math.max(lead - gone, shrunk)];
    const growth = ((weights[at - 1] - weight) / Math.max(...weights)) * progress * greatest;
    return [first + at, weight * unit + growth];
  });
  const left = viewport - (lead - gone) - sum(items.slice(1).map(([, length]) => length));
  return left > NEAR ? [...items, [first + weights.length, Math.max(left, shrunk)]] : items;
}

export const carouselRules = {
  carouselItems({ rule, given, near, around, like }) {
    const read = (name, what) => numberOf(around(name, what), name);
    const [viewport, offset] = [read(rule.viewport, "the size of the viewport"), read(rule.offset, "how far the carousel is scrolled")];
    const weights = given("flexWeights");
    const least = numberOf(given("shrinkExtent") ?? 0, "shrinkExtent");
    const most = near("itemExtent");
    if (!weights && most === undefined) throw new Missing("It shrinks the items of the carousel, and the facts do not include itemExtent or flexWeights");
    const items = weights
      ? weightedItems({ weights: weights.map((weight) => numberOf(weight, "flexWeights")), least, offset, viewport, isWhole: given("consumeMaxWeight") !== false })
      : evenItems({ most: Math.min(numberOf(most, "itemExtent"), viewport), least, offset, viewport });
    const isDown = near("scrollDirection") === "vertical";
    const empty = sum(items.filter(([index]) => index < 0).map(([, length]) => length));
    const room = { [isDown ? "top" : "start"]: { value: round(empty), unit: "dp" } };
    const lengths = items.filter(([index]) => index >= 0);
    return {
      gives: [
        ...(empty ? [like(rule.gives.before, room)] : []),
        ...lengths.map(([index, length]) => like(isDown ? rule.gives.height : rule.gives.width, round(length), { unit: "dp", on: `item-${index + 1}` })),
      ],
    };
  },
};
