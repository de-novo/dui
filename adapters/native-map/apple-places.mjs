// Values of SwiftUI, UIKit and AppKit that depend on what stands around the view: the padding that
// a scene gives its content, a scroll view that leaves its content whole, the border of a scroll
// view and a label that is off in the appearance around them, and the shadow of a view. The
// numbers are in rules/input/native-surroundings.v1.json, as the reference hosts measured them.
import { Missing } from "./missing-fact.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
/** The name of a constant, given alone or as a value of the SDK. */
const wordOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : typeof value?.api === "string" ? wordOf(value.api) : value);

/** What a call names one of its arguments, or the call's only argument. */
const argument = ({ value }, name) => (isObject(value) ? value[name] : undefined);

/** The color of a measured part in the appearance around the view. */
/** The color of a pair for the appearance around the view. */
export const schemeColor = (colors, { rule, around }) => own(colors, around(rule.scheme, "the appearance around the view"));

/** The first letter with a direction decides that of the line, as Unicode's bidirectional rules say. */
const RIGHT_TO_LEFT = /^[^\p{L}]*[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}\p{Script=Adlam}]/u;

const SIDES = ["top", "leading", "bottom", "trailing"];

/** The sides that a set of edges names. */
function sidesOf(value) {
  const names = [value].flat().map(wordOf);
  const unknown = names.find((name) => name !== "all" && !SIDES.includes(name));
  if (unknown !== undefined) throw new Missing(`The edge ${JSON.stringify(unknown)} is not known`);
  return names.includes("all") ? SIDES : SIDES.filter((side) => names.includes(side));
}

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

  /** A stroke that stands away from the edge of its box: the outset is that of its outer edge. */
  strokeOutset({ rule, read: [{ path, value }], near, like }) {
    const width = near(rule.width) ?? 0;
    return { last: [like(path, value - width, { unit: "dp" })] };
  },

  /** The insets of a background, larger by the margins of its view at the edges that it names. */
  marginInsets({ rule, read: [{ value }], near, take, around, like }) {
    const edges = sidesOf(value);
    const margins = around(rule.margins, "the margins of the view");
    const insets = near(rule.insets) ?? {};
    const sides = SIDES.map((side) => [side, (insets[side] ?? 0) + (edges.includes(side) ? margins[side] : 0)]);
    if (sides.some(([, length]) => !Number.isFinite(length))) throw new Missing("The margins of the view are not given for each edge");
    take(rule.insets);
    return { gives: [like(rule.gives, Object.fromEntries(sides.map(([side, length]) => [side, { value: length, unit: "dp" }])))] };
  },

  /** A text without a side of its own that begins where its writing direction says, or its first
   * letter when the app gives no direction. */
  naturalSide({ rule, read: [{ value }], near, around, like }) {
    if (value !== true || !["natural", undefined].includes(wordOf(near(rule.alignment)))) return {};
    if (["leftToRight", "rightToLeft"].includes(wordOf(near(rule.direction)))) return { gives: [like(rule.gives, "natural")] };
    const isTurned = RIGHT_TO_LEFT.test(around(rule.text, "the text of the field"));
    return { gives: [like(rule.gives, isTurned ? "right" : "left")] };
  },

  /** A text without a side of its own stands where its writing direction begins, which is the
   * usual case, or where the language of the user begins (NSTextLayoutManager.h). */
  languageSide({ rule, read, near, around, like }) {
    if (read.at(-1).value !== false || !["natural", undefined].includes(wordOf(near(rule.alignment)))) return {};
    const isTurned = around(rule.direction, "the direction of the language of the user") === "rightToLeft";
    return { gives: [like(rule.gives, isTurned ? "right" : "left")] };
  },

  /** An attribute that paints a text without moving it (NSTextLayoutManager.h) is that
   * attribute of the run that it covers. */
  renderingAttribute({ rule, read, like }) {
    const { renderingAttribute, _: first = renderingAttribute, value } = read.at(-1).value ?? {};
    const name = first?.value ?? first;
    if (!rule.names.includes(name) || value === undefined) throw new Missing(`${name} is no attribute that only paints the text`);
    return { gives: [like(`${rule.gives}.${name}`, value !== null && typeof value === "object" && "value" in value ? value.value : value)] };
  },

  /** A link in a text view has the attributes that the view gives its links over its own. */
  linkedText({ rule, read, around, like }) {
    if ([null, undefined].includes(read.at(-1).value)) return {};
    const given = around(rule.attributes, "the attributes that the text view gives its links");
    const names = Object.keys(given).filter((name) => given[name] !== null);
    const unknown = names.find((name) => !rule.names.includes(name));
    if (unknown) throw new Missing(`${unknown} is no attribute that only paints the text`);
    return { gives: names.map((name) => like(`${rule.gives}.${name}`, given[name])) };
  },
};
