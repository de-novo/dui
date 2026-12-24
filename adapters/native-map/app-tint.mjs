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

/** The hue of a color in degrees; a gray has that of red. */
function hueOf(channels) {
  const [least, most] = [Math.min(...channels), Math.max(...channels)];
  if (least === most) return 0;
  const at = channels.indexOf(most);
  return 60 * (2 * at + (channels[(at + 1) % 3] - channels[(at + 2) % 3]) / (most - least));
}

/** The channels of a color as AppKit gives them to a picture: in its pure hue, turned by so many
 * degrees, then in its saturation around the mean of the channels, then in its brightness. */
function painted(channels, turn) {
  const hue = hueOf(channels) + turn;
  const pure = [0, 120, 240].map((middle) => {
    const away = Math.abs((((hue - middle) % 360) + 540) % 360 - 180);
    return Math.min(Math.max(2 - away / 60, 0), 1);
  });
  const [least, most] = [Math.min(...channels), Math.max(...channels)];
  const gray = sum([1, 1, 1], pure) / 3;
  return pure.map((value) => most * gray + (most - least) * (value - gray));
}

/** The color that a shade of the rules makes from a tint. */
export function shadeOf(shade, tint) {
  if (typeof shade === "string") return shade;
  const channels = shade.turned === undefined ? channelsOf(tint) : painted(channelsOf(tint), shade.turned);
  const luma = sum(LUMA, channels);
  const gray = 255 * encoded(sum(LUMINANCE, channels.map((value) => linear(value / 255))));
  const { base = 0, own: share = 0, luma: byLuma = 0, gray: byGray = 0, most, opacity, veil = 0 } = luma > shade.above || gray > shade.aboveGray ? { ...shade, ...shade.bright } : shade;
  const made = channels.map((value) => {
    const all = base + share * value + byLuma * luma + byGray * gray;
    const seen = Math.min(Math.max(most ? Math.min(all, most[0] + most[1] * value) : all, 0), 255);
    return byte(seen + veil * (255 - seen));
  });
  return `#${made.join("")}${opacity === undefined ? "" : byte(255 * opacity)}`;
}

/** The colors of a look, by name and scheme, in a view with a tint: those that every way to say it
 * changes, the groups that this one names, and its own. */
function tinted(rules, tint, by) {
  const all = [rules, ...(by.with ?? []).map((name) => rules.groups[name]), by];
  const [tokens, shades] = ["tokens", "shades"].map((field) => all.flatMap((one) => one[field] ?? []));
  const same = tokens.map((token) => [token, { light: tint, dark: tint }]);
  const made = shades.flatMap(({ tokens: names, ...of }) => names.map((token) => [token, Object.fromEntries(SCHEMES.map((scheme) => [scheme, shadeOf(of[scheme] ?? of.both, tint)]))]));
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
 * how the app gave them, because some ways give way to another around them. What this one does not
 * change stays as it is around it. */
export function tintAt(platform, widget, around) {
  const rules = own(platforms, platform);
  const said = rules && saidBy(widget, rules.says);
  if (!said) return around;
  const yields = said.by.yields?.includes(around?.said);
  if (said.value === null) return yields ? around : undefined;
  const value = color(said.value)?.replace(/ff$/, "");
  if (!value) return around;
  const colors = tinted(rules, value, said.by);
  return yields ? { ...around, colors: { ...colors, ...around.colors } } : { said: said.by.arguments[0], colors: { ...around?.colors, ...colors } };
}
