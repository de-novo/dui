// Colors of marks and veils that come and go.
import { gap } from "./motion-table.mjs";

/** `#rrggbb` or `#rrggbbaa` at a share of its own opacity. */
export function faded(color, share, what) {
  const [, rgb, alpha = "ff"] = String(color).match(/^#([0-9a-f]{6})([0-9a-f]{2})?$/i) ?? gap("A motion value is not known", what);
  const left = Math.round(parseInt(alpha, 16) * share);
  return `#${rgb}${left === 255 ? "" : left.toString(16).padStart(2, "0")}`.toLowerCase();
}

/** The color without its own opacity, for what sets another one. */
export const opaque = (color, what) => faded(String(color).slice(0, 7), 1, what);
