// A measured offset takes precedence over either controller position. Keep
// the original missing-measurement error if the controller names no item.
import { Missing } from "./missing-fact.mjs";
import { numberOf, viewportItems } from "./scroll-facts.mjs";

export const carouselRules = {
  carouselItems({ rule, given, near, around, like }) {
    const read = (name, what) => numberOf(around(name, what), name);
    const viewport = read(rule.viewport, "the size of the viewport");
    const weights = given("flexWeights")?.map((weight) => numberOf(weight, "flexWeights"));
    const consumeMaxWeight = given("consumeMaxWeight");
    const initialItem = given("initialItem");
    const leadingItem = given("leadingItem");
    const least = numberOf(given("shrinkExtent") ?? 0, "shrinkExtent");
    const extent = near("itemExtent");
    if (!weights && extent === undefined) throw new Missing("It shrinks the items of the carousel, and the facts do not include itemExtent or flexWeights");
    const most = weights ? undefined : numberOf(extent, "itemExtent");
    let offset;
    try {
      offset = read(rule.offset, "how far the carousel is scrolled");
    } catch (error) {
      if (initialItem === undefined && leadingItem === undefined) throw error;
    }
    const { items, dimension, before } = viewportItems("carouselItems", {
      viewport, weights, consumeMaxWeight, initialItem, leadingItem, least, most, offset, axis: near("scrollDirection"),
    });
    return { gives: [
      ...(before ? [like(rule.gives.before, before)] : []),
      ...items.map(({ on, value }) => like(rule.gives[dimension], Number(value), { unit: "dp", on })),
    ] };
  },
};
