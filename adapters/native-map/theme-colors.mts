// Look tables and SDK class names belong to the host. Rust resolves the
// schemes, copies, token fallbacks and colors that each design supplies.
import { readFileSync } from "node:fs";
import { nameIn } from "./content.mts";
import { tokens, colorsOf } from "./look-colors.mts";
import { project } from "./rust.mts";
import { resolve } from "./observations.mts";

type Fields = Record<string, any>;

const { platforms } = JSON.parse(
  readFileSync(new URL("../../rules/input/theme-colors.v1.json", import.meta.url), "utf8"),
);
const own = (object: Fields, key: string) =>
  object && Object.hasOwn(object, key) ? object[key] : undefined;
const node = (value: any) => !!value && typeof value === "object" && typeof value.type === "string";
const select = (theme: Fields, names: string[]) =>
  Object.fromEntries(names.map((name) => [name, theme[name]]));

// Unknown SDK brightness arguments can be objects or non-finite host
// numbers. Preserve them by identity, even when a wire response is cached.
function schemes() {
  const refs: unknown[] = [];
  function hold(value: unknown) {
    if (value == null || typeof value === "string") return value;
    const index = refs.indexOf(value);
    return { ref: index < 0 ? refs.push(value) - 1 : index, incomparable: Number.isNaN(value) };
  }
  const restore = (value: any) =>
    value?.ref === undefined ? (value ?? undefined) : refs[value.ref];
  const observe = (item: Fields) => item && { ...item, scheme: hold(item.scheme) };
  const looks = (items: Fields[]) =>
    items.map((item) => ({ scheme: restore(item.scheme), colors: item.colors }));
  return { hold, restore, observe, looks };
}

export function themeColors(platform: string, theme: Fields, type: string, around?: any) {
  const rules = own(platforms, platform);
  if (!rules || !theme) return;
  const source = theme[rules.scheme];
  const seed = theme[rules.seed];
  const refs = schemes();
  const args = node(source) ? source.arguments : undefined;
  const { scheme, colors, read } = resolve("palette", {
    platform,
    type,
    around: refs.observe(around),
    brightness: refs.hold(theme[rules.brightness]),
    own: select(theme, rules.own ?? []),
    kind: node(source) ? nameIn(platform, source.type, rules.makes) : undefined,
    args: args && { ...args, brightness: refs.hold(args.brightness) },
    seed,
    useSeed: !!seed,
  });
  return {
    scheme: refs.restore(scheme),
    colors,
    read: read.map((key: string | null) => key ?? undefined),
  };
}

function companion(platform: string, data: Fields, around?: Fields[], defaults?: Fields) {
  const refs = schemes();
  const { names, constants, look } = platforms[platform].beside;
  const theme = select(data, ["brightness", ...Object.keys(names)]);
  theme.brightness = refs.hold(theme.brightness || undefined);
  const constantsByName = tokens(look, Object.values(theme), constants);
  const result = resolve(defaults ? "inside" : "beside", {
    platform,
    around: around?.map(refs.observe),
    theme,
    constants: constantsByName,
    defaults,
  });
  return { looks: refs.looks(result.looks), read: result.read };
}

function inside(platform: string, theme: Fields, around: Fields[]) {
  const { argument, look, takes } = platforms[platform]?.beside?.inside ?? {};
  if (!argument) return;
  const data = node(theme[argument]) ? (theme[argument].arguments ?? {}) : {};
  const { looks, read } = companion(platform, data, around, tokens(look, Object.values(takes)));
  return { theme: data, looks, unread: project("theme_unread", data, read), argument };
}

function outside(platform: string, theme: Fields, around: Fields[]) {
  const { look, outside } = platforms[platform].beside;
  const defaults = tokens(look, [outside.seed, ...Object.values(outside.takes)]);
  const refs = schemes();
  return refs.looks(
    resolve("outside", {
      platform,
      around: around.map(refs.observe),
      brightness: refs.hold(theme.brightness),
      defaults,
    }),
  );
}

export const colorReaders = (platform: string) => ({
  look: own(platforms, platform)?.beside?.look,
  of: (theme: Fields, type: string, around?: Fields) => themeColors(platform, theme, type, around),
  beside: (theme: Fields, around?: Fields[]) => companion(platform, theme, around),
  inside: (theme: Fields, looks: Fields[]) => inside(platform, theme, looks),
  outside: (theme: Fields, looks: Fields[]) => outside(platform, theme, looks),
});

export const colorPairs = (themes: Fields[]) =>
  resolve(
    "pair",
    themes.map(({ scheme, colors }) => ({ scheme: String(scheme), colors })),
  );
export function seedColors(platform: string, seed: unknown) {
  const colors = resolve("seed", { platform, seed });
  // An invalid direct seed cannot supply a required following token.
  const [required] = Object.values(platforms[platform].follows ?? {});
  if (!colors && required)
    throw new TypeError("Cannot read properties of undefined (reading '" + required + "')");
  return colors ?? {};
}

export function withThemeColors(control: Fields, around?: Fields) {
  const theme = project("theme_source", control, around);
  if (!theme) return control;
  const used = colorsOf(control.look, control.kind, control.variant ?? null);
  const keys = resolve("used", { keys: Object.keys(theme.colors), used: [...used] });
  return project("theme_result", control, theme, keys);
}
