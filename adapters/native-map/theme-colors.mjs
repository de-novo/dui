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

// Unknown SDK brightness arguments can be objects or non-finite host
// numbers. Preserve them by identity, even when a wire response is cached.
function schemes() {
  const refs = [];
  function hold(value) {
    if (value == null || typeof value === "string") return value;
    const index = refs.indexOf(value);
    return { ref: index < 0 ? refs.push(value) - 1 : index, incomparable: Number.isNaN(value) };
  }
  const restore = (value) => value?.ref === undefined ? value ?? undefined : refs[value.ref];
  const observe = (item) => item && { ...item, scheme: hold(item.scheme) };
  const looks = (items) => items.map((item) => ({ scheme: restore(item.scheme), colors: item.colors }));
  return { hold, restore, observe, looks };
}

export function themeColors(platform, theme, type, around) {
  const rules = own(platforms, platform);
  if (!rules || !theme) return;
  const source = theme[rules.scheme];
  const seed = theme[rules.seed];
  const refs = schemes();
  const args = node(source) ? source.arguments : undefined;
  const { scheme, colors, read } = resolve("palette", {
    platform, type, around: refs.observe(around), brightness: refs.hold(theme[rules.brightness]), own: select(theme, rules.own ?? []),
    kind: node(source) ? nameIn(platform, source.type, rules.makes) : undefined,
    args: args && { ...args, brightness: refs.hold(args.brightness) }, seed, useSeed: !!seed,
  });
  return { scheme: refs.restore(scheme), colors, read: read.map((key) => key ?? undefined) };
}

function tokens(look, names) {
  return Object.fromEntries(["light", "dark"].map((scheme) => [scheme,
    Object.fromEntries(names.map((name) => [name, colorIn(look, name, scheme)])),
  ]));
}

function companion(platform, data, around, defaults) {
  const refs = schemes();
  const { names, constants, look } = platforms[platform].beside;
  const theme = select(data, ["brightness", ...Object.keys(names)]);
  theme.brightness = refs.hold(theme.brightness || undefined);
  const keys = Object.values(theme).filter((v) => typeof v === "string" && v.startsWith(constants.of + ".")).map((v) => v.split(".").at(-1));
  const constantsByName = tokens(look, keys.map((key) => own(constants.same, key) ?? key));
  const result = resolve(defaults ? "inside" : "beside", { platform, around: around?.map(refs.observe), theme, constants: constantsByName, defaults });
  return { looks: refs.looks(result.looks), read: result.read };
}

function inside(platform, theme, around) {
  const { argument, look, takes } = platforms[platform]?.beside?.inside ?? {};
  if (!argument) return;
  const data = node(theme[argument]) ? (theme[argument].arguments ?? {}) : {};
  const { looks, read } = companion(platform, data, around, tokens(look, Object.values(takes)));
  return { theme: data, looks, unread: Object.keys(data).filter((name) => !read.includes(name)), argument };
}

function outside(platform, theme, around) {
  const { look, outside } = platforms[platform].beside;
  const defaults = tokens(look, [outside.seed, ...Object.values(outside.takes)]);
  const refs = schemes();
  return refs.looks(resolve("outside", { platform, around: around.map(refs.observe), brightness: refs.hold(theme.brightness), defaults }));
}

export const colorReaders = (platform) => ({
  look: own(platforms, platform)?.beside?.look,
  of: (theme, type, around) => themeColors(platform, theme, type, around),
  beside: (theme, around) => companion(platform, theme, around),
  inside: (theme, looks) => inside(platform, theme, looks),
  outside: (theme, looks) => outside(platform, theme, looks),
});

export const colorPairs = (themes) => resolve("pair", themes.map(({ scheme, colors }) => ({ scheme: String(scheme), colors })));
export function seedColors(platform, seed) {
  const colors = resolve("seed", { platform, seed });
  // An invalid direct seed cannot supply a required following token.
  const [required] = Object.values(platforms[platform].follows ?? {});
  if (!colors && required) throw new TypeError("Cannot read properties of undefined (reading '" + required + "')");
  return colors ?? {};
}

export function withThemeColors(control, around) {
  const theme = around?.beside?.look === control.look ? around.beside : around;
  if (!theme) return control;
  const used = colorsOf(control.look, control.kind, control.variant ?? null);
  const keys = resolve("used", { keys: Object.keys(theme.colors), used: [...used] });
  const scheme = control.scheme ?? theme.scheme;
  return { ...control, ...(scheme ? { scheme } : {}), ...(keys.length ? { colors: select(theme.colors, keys) } : {}) };
}
