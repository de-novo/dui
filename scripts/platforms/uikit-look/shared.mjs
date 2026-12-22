// Helpers the UIKit control builders share.
import { round } from "../look-facts.mjs";

/// A part that shows the text of one slot on one line.
export const text = (name, slot, style = {}) => ({ name, style: { whiteSpace: "nowrap", ...style }, slot });

/// What the table names as open when the host has not measured it.
export const unmeasured = (what, ...conditions) => ({
  ...(conditions.length ? { if: conditions } : {}),
  what: `${what}, which the UIKit host has not measured`,
});

/// The radius of a corner whose edge, `depth` points inside the top, lies `inset` points from
/// where the corner's box begins: (r − inset)² + (r − depth)² = r².
export const cornerAt = (inset, depth) => round(inset + depth + Math.sqrt(2 * inset * depth));

/// The opacity that turns `color` over `window` into `seen`, from the channel that changes
/// most, to two decimals.
export function opacity(color, seen, window) {
  const channels = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  const [from, to, base] = [channels(color), channels(seen), channels(window)];
  const at = [0, 1, 2].reduce((best, one) => (Math.abs(from[one] - base[one]) > Math.abs(from[best] - base[best]) ? one : best), 0);
  return round((to[at] - base[at]) / (from[at] - base[at]));
}

/// A probe of the light active picture of a case, as the scene recorded it.
export const seen = (facts, id, name, scheme = "light") => facts.case(id).scenes[scheme].measured[name];

/// The light and dark colors of a color probe, to give as `under` of another color.
export const pair = (facts, id, name) => ({ light: seen(facts, id, name), dark: seen(facts, id, name, "dark") });
