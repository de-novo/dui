// The colors that `UIConfigurationColorTransformer` makes of the color a configuration is given.
// Asked on the runtime of an iPhone (iOS 26.5) with colors of each channel; the answers for the
// monochrome tint are those of `UIColor.secondaryLabel`.
import { schemeColor } from "./apple-places.mjs";
import { Missing } from "./missing-fact.mjs";

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : undefined);
const isColor = (value) => Array.isArray(value) && value.length === 4 && value.every(Number.isFinite);

// The share of each channel in the light of a color (ITU-R BT.709).
const LIGHT = [0.2126, 0.7152, 0.0722];
const fromLinear = (part) => (part <= 0.0031308 ? part * 12.92 : 1.055 * part ** (1 / 2.4) - 0.055);

/** The gray that UIKit makes of a color: it weighs the channels as they are written, and takes the sum
 * for linear light. */
export function grayOf([red, green, blue, alpha]) {
  const light = [red, green, blue].reduce((sum, part, at) => sum + (part / 255) * LIGHT[at], 0);
  const gray = Math.round(fromLinear(light) * 255);
  return [gray, gray, gray, alpha];
}

export const transformedColorRules = {
  /** The color of a configuration after its transformer. One that the application wrote gives the color
   * that it returns. */
  transformedColor({ rule, read, near, take, like, ...more }) {
    const { value } = read.at(-1);
    if (value === null) return {};
    const changed = (color) => ({ last: [like(rule.gives, color)] });
    if (isColor(value)) return changed(value);
    const name = lastName(value);
    // The tint of the platform's own choice: the color itself, unless the row is in another state.
    if (name === "preferredTint") return {};
    if (name === "monochromeTint") return changed(schemeColor(rule.colors, { rule, ...more }));
    if (name !== "grayscale") throw new Missing(`What the color transformer ${name ?? ""} of the application returns`);
    const color = near(rule.color);
    if (!isColor(color)) throw new Missing("The color before its transformer is no color of its own");
    take(rule.color);
    return changed(grayOf(color));
  },
};
