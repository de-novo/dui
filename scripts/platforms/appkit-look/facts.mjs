// Reads the cases of rules/controls/measured/appkit.v1.json for the table builders.
import { round } from "../look-facts.mjs";

export { Facts, round } from "../look-facts.mjs";

export const SIZES = ["mini", "small", "regular", "large", "extraLarge"];

/// The model's name of an `NSControl.ControlSize`: `extraLarge` is `extra-large`.
export const sizeName = (size) => size.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

/// The style of each size that differs from the regular one, as `when` entries.
export function sized(style) {
  const regular = style("regular");
  const entries = [];
  for (const size of SIZES.filter((one) => one !== "regular")) {
    const own = style(size);
    const changed = Object.fromEntries(
      Object.entries(own).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(regular[key])),
    );
    if (Object.keys(changed).length) entries.push({ if: [`size:${sizeName(size)}`], style: changed });
  }
  return { regular, entries };
}
