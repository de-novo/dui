// Values of SwiftUI, UIKit and AppKit that depend on what stands around the view: the padding that
// a scene gives its content, a scroll view that leaves its content whole, the border of a scroll
// view and a label that is off in the appearance around them, and the shadow of a view. The
// numbers are in rules/input/native-surroundings.v1.json, as the reference hosts measured them.
import { Missing } from "./missing-fact.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const wordOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** What a call names one of its arguments, or the call's only argument. */
const argument = ({ value }, name) => (isObject(value) ? value[name] : undefined);

/** The color of a measured part in the appearance around the view. */
const schemeColor = (colors, { rule, around }) => own(colors, around(rule.scheme, "the appearance around the view"));

export const applePlaceRules = {
  /** The padding of the scene at the edges that the view names: all of them unless it says so. */
  scenePadding({ rule, read: [fact], like }) {
    const kind = wordOf(argument(fact, "_") ?? "automatic");
    const isWhole = !isObject(fact.value);
    const edges = isWhole ? fact.value : argument(fact, "edges");
    if (!isWhole && kind !== "automatic") throw new Missing(`The ${kind} padding of a scene is not measured`);
    const length = { value: rule.length, unit: "dp" };
    return { gives: [like(rule.gives, { edges: { value: wordOf(edges) ?? "all" }, length })] };
  },

  /** A scroll view whose content also shows outside of it. */
  unclipped({ rule, read: [fact], like }) {
    const isWhole = (isObject(fact.value) ? argument(fact, "_") : fact.value) ?? true;
    return { gives: isWhole ? [like(rule.gives, false)] : [] };
  },

  /** A border whose color belongs to the appearance around the view. */
  borderType({ rule, read: [fact], like, ...more }) {
    const type = own(rule.types, wordOf(fact.value));
    if (type === undefined) throw new Missing(`The border ${fact.value} is not known`);
    if (type === null) return {};
    const color = schemeColor(type, { rule, ...more });
    const { box, width, color: paint } = rule.gives;
    return { gives: [...Object.entries(box).map(([path, value]) => like(path, value)), like(width, rule.width, { unit: "dp" }), like(paint, color)] };
  },

  /** A label that is off has one color, whatever color its text is given. */
  disabledText({ rule, read: [fact], like, ...more }) {
    return fact.value === false ? { last: [like(rule.gives, schemeColor(rule.colors, { rule, ...more }))] } : {};
  },

  /** A label that is marked shows its color for that, when it has one. */
  highlightedText({ rule, read: [fact], near, like }) {
    const color = near(rule.color);
    return fact.value === true && color ? { last: [like(rule.gives, color)] } : {};
  },

  /** The font that the appearance of a bar button starts with, which its style decides. */
  barButtonFont({ rule, read: [fact], like }) {
    const weight = own(rule.weights, wordOf(fact.value));
    if (!weight) throw new Missing(`The style ${fact.value} of a bar button is not known`);
    const font = { value: { pointSize: { value: rule.size, unit: "dp" }, weight: { value: weight } } };
    return { gives: [like(rule.gives, { font })] };
  },

  /** The shadow of a whole view, given as an object: its blur is the radius, and it goes up. */
  viewShadow({ rule, read: [{ value }], like }) {
    if (value === null) return {};
    const { shadowColor = rule.usual, shadowBlurRadius: radius = 0, shadowOffset = {} } = value.arguments ?? value;
    const { width = 0, height = 0 } = shadowOffset;
    const length = (one) => ({ value: one, unit: "dp" });
    return { gives: [like(rule.gives, { color: { value: shadowColor }, radius: length(radius), x: length(width), y: length(-height) })] };
  },
};
