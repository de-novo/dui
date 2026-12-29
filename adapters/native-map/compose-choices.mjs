// Named values of Compose that depend on what stands around the element: the insets of the
// window, the density of the screen, the elevation of the surfaces above, the font behind a
// typeface, and the outline that the app's own code draws for a size. chosen-values.mjs says how
// a value names one of them.
import { androidValue } from "./android-host.mts";
import { display, measurement } from "./observations.mts";
import { Missing } from "./missing-fact.mts";
import { numberOf } from "./scroll-facts.mjs";

const inner = (item) => (item !== null && typeof item === "object" && "value" in item ? item.value : item);
const lengthOf = (item) => (item === undefined || item === null ? 0 : numberOf(inner(item), "an inset"));

/** The family name of a font: the name that the value gives, or the one that its file holds. */
function familyOf(item, rule, around) {
  const value = inner(item);
  if (typeof value === "string" && !value.startsWith("R.")) return value;
  if (Array.isArray(value) && value.length) return familyOf(value[0], rule, around);
  const args = value?.args ?? {};
  for (const name of rule.members) if (name in args) return familyOf(args[name], rule, around);
  const file = typeof value === "string" ? value : value?.file;
  if (!file) throw new Missing("The value names no font");
  return around(`${rule.name}@${file}`, `the family name in the font ${file}`);
}

export const composeChoices = {
  /** The insets of some system parts together, on the edges that a component keeps free. */
  insets({ rule, around }) {
    const given = rule.of.map((name) => around(name, "the parts of the screen that the system covers"));
    const direction = rule.edges.includes("start") ? around(rule.direction, "whether the text runs from left to right") : undefined;
    const input = { edges: rule.edges, direction };
    const sides = display("insets", input);
    const values = Object.fromEntries(sides.map((edge) => [edge, given.map((value) => lengthOf(value?.[edge]))]));
    return display("insets", { ...input, values });
  },

  /** The insets of a system part at their greatest, also while the part is hidden. */
  greatestInsets({ args, around }) {
    const part = inner(args.rulers)?.api;
    if (!part) throw new Missing("The value names no part of the system");
    return around(`${part}@maximum`, "the greatest insets of that part");
  },

  /** A line of one pixel of the screen. Everything but a line takes the length zero. */
  hairline({ rule, path, around }) {
    const input = { lines: rule.lines, path };
    const value = display("hairline", input);
    if (!value.needDensity) return value;
    const density = numberOf(around(rule.density, "the pixels of the screen in one dp"), rule.density);
    return display("hairline", { ...input, density: measurement(density) });
  },

  /** The color of a surface, tinted more the higher it lies over all surfaces around it. */
  tonalSurface({ rule, args, around }) {
    const surface = inner(args.surface);
    if (around(rule.isTinted, "whether surfaces are tinted by their elevation") === false) return surface;
    const height = numberOf(around(rule.above, "the elevation of the surfaces around the element"), rule.above) + lengthOf(args.elevation);
    if (height === 0) return surface;
    const tint = inner(args.surfaceTint);
    if (Array.isArray(tint) && !Array.isArray(surface)) throw new Missing("The value has the tint of a surface without the color of the surface");
    return androidValue("surface", { surface, height, tint, api: rule.tint });
  },

  /** A color role of the scheme that the system makes from the wallpaper. */
  wallpaper({ rule, args, around }) {
    const role = inner(args.role);
    if (typeof role !== "string") throw new Missing("The value names no role of the color scheme");
    return around(rule.color.replace("*", role.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`)), "the colors that the system makes from the wallpaper");
  },

  /** Columns or rows of a lazy grid that depend on the room for them, less its padding. */
  cells({ rule, name, args, fact, around }) {
    const axis = display("gridAxis", { rule, columns: JSON.stringify(fact.value?.columns ?? "") });
    const room = numberOf(around(axis.room, "the room for the grid"), axis.room);
    const ends = axis.ends.map((key) => lengthOf(fact.value?.[key]));
    const size = numberOf(inner(args[rule.sizes[name]]), rule.sizes[name]);
    const gap = lengthOf(fact.value?.[axis.gap]);
    const result = display("cells", { name, room, ends, size, gap });
    if (!result.item) return result;
    return { cells: result.cells, sizes: Array(result.count).fill(result.item) };
  },

  /** A shift of the baseline by a share of the font's ascent, in whole pixels of the screen. */
  shiftOfAscent({ rule, name, args, around }) {
    const share = rule.shares[name] ?? numberOf(inner(args.multiplier), "multiplier");
    const ratio = numberOf(around(rule.density, "the pixels of the screen in one dp"), rule.density);
    const ascent = numberOf(around(rule.ascent, "the ascent of the font at its size"), rule.ascent);
    return display("shiftOfAscent", { share, density: measurement(ratio), ascent });
  },

  family: ({ rule, args, around }) => familyOf({ value: { args } }, rule, around),

  /** The outline that the app's shape draws for the laid-out size. */
  outlineResult({ api, args }) {
    const outline = inner(args.result);
    if (outline === undefined) throw new Missing(`${api} is code of the app, and the facts do not include what it returns`);
    return { shape: "Outline", outline };
  },

  /** What the app's code returns for the laid-out size, in the form that its reader takes. */
  callbackResult({ rule, api, args }) {
    const result = inner(args.result);
    if (result === undefined) throw new Missing(`${api} is code of the app, and the facts do not include what it returns`);
    return rule.as ? { ...rule.with, [rule.as]: result } : result;
  },
};
