// Look tables and SDK class names belong to the host. Rust resolves the
// schemes, copies, token fallbacks and colors that each design supplies.
import { readFileSync } from "node:fs";
import { nameIn } from "./content.mts";
import { colorIn, colorsOf } from "./look-colors.mjs";
import { resolve } from "./style-resolution.mjs";

const { platforms } = JSON.parse(readFileSync(new URL("../../rules/input/theme-colors.v1.json", import.meta.url), "utf8"));
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const node = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const select = (theme, names) => Object.fromEntries(names.map((name) => [name, theme[name]]));

export function themeColors(platform, theme, type, around) {
  const rules = own(platforms, platform);
  if (!rules || !theme) return;
  const source = theme[rules.scheme];
  const seed = theme[rules.seed];
  const { scheme, colors, read } = resolve("palette", {
    platform, type, around, brightness: theme[rules.brightness], own: select(theme, rules.own ?? []),
    kind: node(source) ? nameIn(platform, source.type, rules.makes) : undefined,
    args: node(source) ? source.arguments : undefined, seed, useSeed: !!seed,
  });
  return { scheme: scheme ?? undefined, colors, read: read.map((key) => key ?? undefined) };
}

function tokens(look, names) {
  return Object.fromEntries(["light", "dark"].map((scheme) => [scheme,
    Object.fromEntries(names.map((name) => [name, colorIn(look, name, scheme)])),
  ]));
}

function observed(platform, data, around) {
  const { names, constants, look } = platforms[platform].beside;
  const theme = select(data, ["brightness", ...Object.keys(names)]);
  const keys = Object.values(theme).filter((v) => typeof v === "string" && v.startsWith(constants.of + ".")).map((v) => v.split(".").at(-1));
  return { platform, around, theme, constants: tokens(look, keys.map((key) => own(constants.same, key) ?? key)) };
}

function inside(platform, theme, around) {
  const { argument, look, takes } = platforms[platform]?.beside?.inside ?? {};
  if (!argument) return;
  const data = node(theme[argument]) ? (theme[argument].arguments ?? {}) : {};
  const { looks, read } = resolve("inside", { ...observed(platform, data, around), defaults: tokens(look, Object.values(takes)) });
  return { theme: data, looks, unread: Object.keys(data).filter((name) => !read.includes(name)), argument };
}

function outside(platform, theme, around) {
  const { look, outside } = platforms[platform].beside;
  const defaults = tokens(look, [outside.seed, ...Object.values(outside.takes)]);
  return resolve("outside", { platform, around, brightness: theme.brightness, defaults });
}

export const colorReaders = (platform) => ({
  look: own(platforms, platform)?.beside?.look,
  of: (theme, type, around) => themeColors(platform, theme, type, around),
  beside: (theme, around) => resolve("beside", observed(platform, theme, around)),
  inside: (theme, looks) => inside(platform, theme, looks),
  outside: (theme, looks) => outside(platform, theme, looks),
});

export const colorPairs = (themes) => resolve("pair", themes);
export const seedColors = (platform, seed) => resolve("seed", { platform, seed }) ?? {};

export function withThemeColors(control, around) {
  const theme = around?.beside?.look === control.look ? around.beside : around;
  if (!theme) return control;
  const used = colorsOf(control.look, control.kind, control.variant ?? null);
  const keys = resolve("used", { keys: Object.keys(theme.colors), used: [...used] });
  const scheme = control.scheme ?? theme.scheme;
  return { ...control, ...(scheme ? { scheme } : {}), ...(keys.length ? { colors: select(theme.colors, keys) } : {}) };
}
