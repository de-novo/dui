// The colors that the theme of an app sets, by the names that the looks have for them:
// rules/input/theme-colors.v1.json. A theme gives its scheme color by color, copies the one
// around it, or lets Material make one from a seed color (tonal-colors.mjs).
import { readFileSync } from "node:fs";
import { color } from "./color-values.mjs";
import { nameIn } from "./content-rules.mjs";
import { colorIn, colorsOf } from "./look-colors.mjs";
import { tonalScheme } from "./tonal-colors.mjs";

const { platforms, tonal } = JSON.parse(readFileSync(new URL("../../rules/input/theme-colors.v1.json", import.meta.url), "utf8"));
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isGiven = ([, value]) => value !== undefined && value !== null;
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const COPY = /\.copy(With)?$/;

/** The colors with those of the widgets that take a color of the scheme only when the app sets one. */
const followed = (colors, { follows = {} }) => ({ ...Object.fromEntries(Object.entries(follows).map(([name, of]) => [name, colors[of]]).filter(isGiven)), ...colors });

/** `#rrggbb`, with the opacity after it when there is one. */
const written = (value) => color(value)?.replace(/ff$/, "");
const hex = (rgb) => written([...rgb, 255]);
const bytesOf = (value) => [1, 3, 5].map((at) => parseInt(value.slice(at, at + 2), 16));

/** The colors with those that a scheme takes from another of its colors when it has none. */
function completed(colors, absent = {}) {
  const of = (name) => colors[name] ?? (own(absent, name) && of(absent[name]));
  const filled = Object.keys(absent).map((name) => [name, of(name)]);
  return { ...Object.fromEntries(filled.filter(isGiven)), ...colors };
}

/** The scheme that Material makes from a seed. A contrast of its own needs other tones. */
function seeded(seed, { style, scheme, contrast = 0 }) {
  const value = written(seed);
  const made = value && contrast === 0 && tonalScheme(bytesOf(value), { style: lastName(style ?? undefined), scheme }, tonal);
  return made && Object.fromEntries(Object.entries(made).map(([name, rgb]) => [name, hex(rgb)]));
}

/** The colors and the brightness of a color scheme, or `undefined` when one of its values is
 * not known. `around` is the scheme that a copy changes. */
function schemeOf(platform, rules, node, around, brightness) {
  const isCopy = COPY.test(node.type);
  const maker = isCopy ? {} : own(rules.makes, nameIn(platform, node.type, rules.makes));
  if (!maker) return;
  const given = Object.fromEntries(Object.entries(node.arguments ?? {}).filter(isGiven));
  const { brightness: named, [maker.seed]: seed, [maker.style]: style, [maker.contrast]: contrast, ...rest } = given;
  const scheme = lastName(named) ?? maker.scheme ?? brightness ?? (isCopy ? around?.scheme : undefined) ?? "light";
  const base = maker.seed ? seeded(seed, { style, scheme, contrast }) : isCopy ? around?.colors : maker.colors;
  if (maker.seed && !base) return;
  const said = Object.entries(rest).map(([name, value]) => [own(rules.names, name) ?? name, written(value)]);
  if (said.some(([, value]) => value === undefined)) return;
  return { scheme, colors: completed({ ...base, ...Object.fromEntries(said) }, isCopy ? {} : rules.absent) };
}

/** What a theme says about colors: `{ colors, scheme, read }`, where `read` are the arguments
 * that it comes from. `type` is the class of the theme. */
export function themeColors(platform, theme, type, around) {
  const rules = own(platforms, platform);
  if (!rules || !theme) return;
  const { [rules.scheme]: node, [rules.seed]: seed, [rules.brightness]: named } = theme;
  const usual = own(rules.themes, type);
  const brightness = lastName(named ?? undefined) ?? usual;
  const made = isNode(node)
    ? schemeOf(platform, rules, node, around, brightness)
    : seed
      ? { scheme: brightness ?? "light", colors: seeded(seed, { scheme: brightness ?? "light" }) }
      : { scheme: brightness ?? "light", colors: {} };
  const read = made?.colors ? [rules.scheme, rules.seed, rules.brightness] : [rules.brightness];
  const alone = (rules.own ?? []).map((name) => [name, written(theme[name])]).filter(isGiven);
  const colors = { ...(made?.colors && followed(made.colors, rules)), ...Object.fromEntries(alone) };
  return { scheme: brightness ?? made?.scheme, colors, read: [...read, ...alone.map(([name]) => name)] };
}

/** The rules of the second design of a platform, which has a theme of its own: Cupertino. */
const besideOf = (platform) => own(platforms, platform)?.beside;

/** A color that can be another one in each scheme. */
function colorFor({ look, constants, dynamic }, value, scheme) {
  if (isNode(value)) return written(value.arguments?.[own(dynamic, value.type)?.[scheme]]);
  if (typeof value !== "string" || !value.startsWith(`${constants.of}.`)) return written(value);
  const name = lastName(value);
  return written(colorIn(look, own(constants.same, name) ?? name, scheme));
}

/** What a theme of the second design says: `{ looks, read }`. `around` is the look that a copy
 * changes, or what the first design decides. Without a brightness the system has the word. */
function besideColors(platform, theme, around = []) {
  const rules = besideOf(platform);
  const named = lastName(theme.brightness ?? undefined);
  const schemes = named ? [named] : around.length ? around.map(({ scheme }) => scheme) : ["light", "dark"];
  const given = Object.entries(rules.names).filter(([name]) => isGiven([name, theme[name]]));
  const known = given.filter(([name]) => schemes.every((scheme) => colorFor(rules, theme[name], scheme)));
  const looks = schemes.map((scheme) => ({
    scheme,
    colors: { ...around.find((one) => one.scheme === scheme)?.colors, ...Object.fromEntries(known.map(([name, token]) => [token, colorFor(rules, theme[name], scheme)])) },
  }));
  return { looks, read: ["brightness", ...known.map(([name]) => name)] };
}

/** The theme of the second design that a theme of the first one brings with it. */
function besideInside(platform, theme, looks) {
  const { argument, look, takes } = besideOf(platform)?.inside ?? {};
  if (!argument) return;
  // A scheme that cannot be read decides these colors too, so they are not known either.
  const from = looks.map(({ scheme, colors, read }) => ({
    scheme,
    colors: read.includes(platforms[platform].scheme) ? Object.fromEntries(Object.entries(takes).map(([token, name]) => [token, colors[name] ?? colorIn(look, name, scheme)])) : {},
  }));
  const data = isNode(theme[argument]) ? (theme[argument].arguments ?? {}) : {};
  const { looks: found, read } = besideColors(platform, data, from);
  return { theme: data, looks: found, unread: Object.keys(data).filter((name) => !read.includes(name)), argument };
}

/** The colors of the first design in an app that has only a theme of the second. */
function besideOutside(platform, theme, looks) {
  const { look, outside } = besideOf(platform);
  const scheme = lastName(theme.brightness ?? undefined) ?? "light";
  const colors = looks.find((one) => one.scheme === scheme)?.colors ?? {};
  const of = (token) => colors[token] ?? colorIn(look, token, scheme);
  const taken = Object.fromEntries(Object.entries(outside.takes).map(([name, token]) => [name, of(token)]));
  return [{ scheme, colors: followed({ ...seeded(of(outside.seed), { scheme }), ...taken }, platforms[platform]) }];
}

/** What reads the colors of a theme on a platform: `of` those of its first design, `beside`
 * those of its second, and `inside` and `outside` what each one brings to the other. */
export const colorReaders = (platform) => ({
  look: besideOf(platform)?.look,
  of: (theme, type, around) => themeColors(platform, theme, type, around),
  beside: (theme, around) => besideColors(platform, theme, around),
  inside: (theme, looks) => besideInside(platform, theme, looks),
  outside: (theme, looks) => besideOutside(platform, theme, looks),
});

/** The colors of the themes for each scheme, by name, as a control has them. */
export function colorPairs(themes) {
  const pairs = {};
  for (const { scheme, colors } of themes) for (const [name, value] of Object.entries(colors)) (pairs[name] ??= {})[scheme] = value;
  return pairs;
}

/** The colors of both schemes that Material makes from a seed color. */
export const seedColors = (platform, seed) =>
  colorPairs(["light", "dark"].map((scheme) => ({ scheme, colors: followed(seeded(seed, { scheme }), platforms[platform]) })));

/** A control with the colors of its theme that its look draws it with. */
export function withThemeColors(control, around) {
  const theme = around?.beside?.look === control.look ? around.beside : around;
  if (!theme) return control;
  const used = colorsOf(control.look, control.kind, control.variant ?? null);
  const colors = Object.entries(theme.colors).filter(([name]) => used.has(name));
  const scheme = control.scheme ?? theme.scheme;
  return {
    ...control,
    ...(scheme ? { scheme } : {}),
    ...(colors.length ? { colors: Object.fromEntries(colors.sort(([a], [b]) => (a < b ? -1 : 1))) } : {}),
  };
}
