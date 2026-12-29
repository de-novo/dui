// Node reads each repository table lazily and owns its live JS references.
import { readFileSync } from "node:fs";
import { rich } from "./rich-text.mts";
import { slotIcons } from "./flutter.mts";
const tables = new Map<string, object>();
const iconPorts = {
  cache: {},
  none: null,
  slotIcons,
  point: String.fromCodePoint,
  omit: (input: object, keys: PropertyKey[]) => {
    const out: Record<PropertyKey, unknown> = { ...input };
    for (const key of keys) delete out[key];
    return out;
  },
  table(name: string) {
    if (!tables.has(name))
      tables.set(
        name,
        JSON.parse(
          readFileSync(new URL(`../../rules/icons/${name}.v1.json`, import.meta.url), "utf8"),
        ),
      );
    return tables.get(name);
  },
};
export const iconSymbol = (set: string, name: unknown, options: object = {}) =>
  rich("iconSymbol", set, name, options, iconPorts);
export const usualIcons = (rules?: object) =>
  rich("usualIcons", rules, undefined, undefined, iconPorts);
export const iconsInside = (rules: object, node: object, around: object, context: object) =>
  rich("iconsInside", rules, node, { around, context }, iconPorts);
export const withIcons = (rules: object, node: object, around: object, nameOf: unknown) =>
  rich("withIcons", rules, node, { around, nameOf }, iconPorts);
