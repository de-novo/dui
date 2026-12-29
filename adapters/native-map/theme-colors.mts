// Look tables and SDK class names belong to the host. Rust resolves the
// schemes, copies, token fallbacks and colors that each design supplies.
import { readFileSync } from "node:fs";
import { catalog } from "./content.mts";
import { tokens, colorsOf } from "./look-colors.mts";
import { call, checkedProject, project } from "./rust.mts";

type Fields = Record<string, any>;
const ports = {
  call,
  project,
  catalog,
  tokens,
  colorsOf,
  none: null,
  string: String,
  items: (source: Iterable<unknown>) => [...source],
  typeError: (message: string) => new TypeError(message),
  platforms: JSON.parse(
    readFileSync(new URL("../../rules/input/theme-colors.v1.json", import.meta.url), "utf8"),
  ).platforms,
};
const live = (name: string, ...args: unknown[]) =>
  checkedProject("live_actions", `themes.${name}`, args, undefined, undefined, ports);
export const themeColors = (platform: string, theme: Fields, type: string, around?: any) =>
  live("colors", platform, theme, type, around);
export const colorReaders = (platform: string) => ({
  look: live("look", platform),
  of: (theme: Fields, type: string, around?: Fields) => themeColors(platform, theme, type, around),
  beside: (theme: Fields, around?: Fields[]) => live("beside", platform, theme, around),
  inside: (theme: Fields, looks: Fields[]) => live("inside", platform, theme, looks),
  outside: (theme: Fields, looks: Fields[]) => live("outside", platform, theme, looks),
});
export const colorPairs = (themes: Fields[]) => live("pairs", themes);
export const seedColors = (platform: string, seed: unknown) => live("seed", platform, seed);
export const withThemeColors = (control: Fields, around?: Fields) => live("apply", control, around);
