// Named values of Android that need a calculation: a color with another lightness.
import { Missing } from "./missing-fact.mjs";
import { chromaOf, hueOf, tonalColor } from "./tonal-colors.mjs";

const inner = (item) => (item !== null && typeof item === "object" && "value" in item ? item.value : item);

export const androidChoices = {
  /** A color of a state list with `lStar`: its hue and its chroma at that lightness. */
  lightness({ args }) {
    const [color, tone] = [inner(args.color), inner(args.lStar)];
    if (!Array.isArray(color) || !Number.isFinite(tone)) throw new Missing("The value does not give the color and its lightness");
    const rgb = color.slice(0, 3);
    return [...tonalColor(hueOf(rgb), chromaOf(rgb), Math.min(100, Math.max(0, tone))), color[3]];
  },
};
