// `background()` and `background(in:)` of SwiftUI name no paint. They show the background style of
// the environment: that of the nearest `backgroundStyle(_:)` around them, or else the color that
// the platform has for it. A `backgroundStyle(_:)` that comes before them is inside and does not
// count (measured with ImageRenderer, macOS 26.5).
import { Missing } from "./missing-fact.mjs";
import { EFFECTS } from "./native-modifiers.mjs";
import { inputWrites } from "./style-facts.mjs";

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

export const appleBackgroundRules = {
  styledBackground({ rule, read, around }) {
    const isStyle = ({ path }) => path === rule.style;
    const paintAfter = (at) => {
      const own = read.slice(at + 1).find(isStyle);
      return own ? own.value : (around(rule.around, "the background style of the environment") ?? { api: rule.usual });
    };
    const painted = (fact, at) => {
      const value = { ...(isObject(fact.value) ? fact.value : {}), style: { value: paintAfter(at) } };
      return { ...fact, unit: undefined, path: rule.gives[fact.path], value };
    };
    return { instead: new Map(read.map((fact, at) => [fact, isStyle(fact) ? [] : [painted(fact, at)]])) };
  },

  /** A paint over the view, on a part of its own that covers it. */
  paintedOver({ rule, read, facts }) {
    const isEffect = ({ platform, path }) => inputWrites(`${platform}/${path}`).some(({ property }) => EFFECTS.has(property));
    if (facts.slice(0, facts.indexOf(read.at(-1))).some(isEffect)) throw new Missing("The effect inside the overlay does not reach it, which needs a wrapper node");
    return { instead: new Map(read.map((fact) => [fact, [{ ...fact, path: rule.gives[fact.path], on: "overlay" }]])) };
  },
};
