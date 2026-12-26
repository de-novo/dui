// Palette data comes from rules/input/theme-colors.v1.json.
import { androidValue } from "./android-kinds.mjs";

export function tonalScheme(seed, { style, scheme }, facts) {
  return androidValue("scheme", { seed, style, scheme, facts });
}
