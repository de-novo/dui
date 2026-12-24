// The color that an app gives everything in a view: `UIView.tintColor` and `View.tint(_:)`. The
// controls inside draw with it, each with the shades its look makes of it. The nearest one wins,
// and none (`null`) brings the color of the system back. rules/input/app-tint.v1.json names where a
// platform says it and the colors of a look that change with it.
import { readFileSync } from "node:fs";
import { color } from "./color-values.mjs";

const { platforms } = JSON.parse(readFileSync(new URL("../../rules/input/app-tint.v1.json", import.meta.url), "utf8"));
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const SCHEMES = ["light", "dark"];

/// How much of the luma each channel is (ITU-R BT.709), and of the luminance in the profile
/// connection space of ICC, where Core Graphics makes a gray.
const LUMA = [0.2126, 0.7152, 0.0722];
const LUMINANCE = [0.2225, 0.7169, 0.0606];
const sum = (weights, channels) => weights.reduce((all, weight, at) => all + weight * channels[at], 0);
const linear = (part) => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4);
const encoded = (part) => (part <= 0.0031308 ? part * 12.92 : 1.055 * part ** (1 / 2.4) - 0.055);
const channelsOf = (value) => [1, 3, 5].map((at) => parseInt(value.slice(at, at + 2), 16));
const byte = (value) => Math.min(Math.max(Math.round(value), 0), 255).toString(16).padStart(2, "0");

/** The color that a shade of the rules makes from a tint. */
export function shadeOf(shade, tint) {
  if (typeof shade === "string") return shade;
  const channels = channelsOf(tint);
  const luma = sum(LUMA, channels);
  const { base = 0, own: share = 0, luma: byLuma = 0, gray: byGray = 0, most, opacity } = luma > shade.above ? { ...shade, ...shade.bright } : shade;
  const gray = 255 * encoded(sum(LUMINANCE, channels.map((value) => linear(value / 255))));
  const made = channels.map((value) => {
    const all = base + share * value + byLuma * luma + byGray * gray;
    return byte(most ? Math.min(all, most[0] + most[1] * value) : all);
  });
  return `#${made.join("")}${opacity === undefined ? "" : byte(255 * opacity)}`;
}

/** The colors of a look, by name and scheme, in a view with a tint. `also` has the colors that only
 * the way it is said changes. */
function tinted(rules, tint, also) {
  const { tokens, shades } = Object.fromEntries(["tokens", "shades"].map((field) => [field, [...rules[field], ...(also[field] ?? [])]]));
  const same = tokens.map((token) => [token, { light: tint, dark: tint }]);
  const made = shades.flatMap(({ tokens: names, ...of }) => names.map((token) => [token, Object.fromEntries(SCHEMES.map((scheme) => [scheme, shadeOf(of[scheme], tint)]))]));
  return Object.fromEntries([...same, ...made]);
}

/** What a widget says about its tint: `{ value, by }` with the rule that reads it; `null` is none. */
function saidBy({ arguments: given, facts = [] }, rules) {
  const said = rules.flatMap((by) =>
    [...by.arguments.map((name) => own(given, name)), ...facts.filter(({ path }) => by.facts.includes(path)).map(({ value }) => value)].map((value) => ({ value, by })),
  );
  return said.findLast(({ value }) => value !== undefined);
}

/** The colors in a widget and around the ones inside it, as `theme` of theme-colors.mjs. `said` is
 * how the app gave them, because some ways do not reach into the view of another. */
export function tintAt(platform, widget, around) {
  const rules = own(platforms, platform);
  const said = rules && saidBy(widget, rules.says);
  if (!said) return around;
  if (said.by.yields?.includes(around?.said)) return around;
  if (said.value === null) return;
  const value = color(said.value)?.replace(/ff$/, "");
  return value ? { said: said.by.arguments[0], colors: tinted(rules, value, said.by) } : around;
}
