// The colors that an Apple toolkit makes from the tint. The host draws every case twice, once with
// the tint of the system and once in an app with its own; a color that is the tint laid over one
// fixed color in both is written so (`$tint/0.18 over #ffffff`), one laid over the window as
// `$tint/0.18`, and both follow the tint of an app.
import { channels, over } from "./look-facts.mjs";

const SCHEMES = ["light", "dark"];
const INACTIVE = /Inactive$/;
const byte = (value) => Math.min(Math.max(Math.round(value), 0), 255);
const hex = (parts) => `#${parts.map((value) => byte(value).toString(16).padStart(2, "0")).join("")}`;
const rgb = (color) => channels(color).slice(0, 3);
const apart = (one, other) => Math.max(...rgb(one).map((value, at) => Math.abs(value - rgb(other)[at])));
const share = (opacity) => Math.round(opacity * 255).toString(16).padStart(2, "0");

/// The color under the tint that comes closest to both colors when so much of the tint is over it.
function under(opacity, tints, colors) {
  if (opacity === 1) return "#000000";
  const [first, second] = tints.map((tint, at) => rgb(colors[at]).map((value, channel) => (value - opacity * rgb(tint)[channel]) / (1 - opacity)));
  return hex(first.map((value, channel) => (value + second[channel]) / 2));
}

/// How a color comes from the tint: `$token`, `$token/opacity over #rrggbb`, or null when no
/// opacity gives both colors to one step of 255. `tints` and `colors` are those of the system and
/// of the app. Less than a twentieth of the tint is none. White and the color of the window come before any other color under the tint.
export function shade(token, tints, colors, window) {
  if (colors.some((color) => color.length !== "#rrggbb".length)) return null;
  const tries = Array.from({ length: 191 }, (_, at) => (at + 10) / 200).flatMap((opacity) =>
    ["#ffffff", window, under(opacity, tints, colors)].map((base, order) => {
      const [usual, own] = tints.map((tint, at) => apart(over(`${tint}${share(opacity)}`, base), colors[at]));
      return { opacity, base, usual, far: Math.max(usual, own), free: order === 2 };
    }),
  );
  const [best] = tries.filter(({ far }) => far <= 1).sort((a, b) => a.free - b.free || a.usual - b.usual || a.far - b.far || b.opacity - a.opacity);
  if (!best) return null;
  return best.opacity === 1 ? `$${token}` : `$${token}/${best.opacity} over ${best.base}`;
}

const pair = ([light, dark]) => ({ light, dark });

/// The shades without the color under them, where that is the window in both schemes: the tint lets
/// through what it stands on, a card or a bar as well as the window of the pictures.
function seenThrough(shades, windows) {
  const parts = shades.map((one) => one.split(" over "));
  return parts.every(([, base], at) => base === windows[SCHEMES[at]].slice(0, 7)) ? parts.map(([color]) => color) : null;
}

/// Writes the colors that follow the tint of an app as shades of it. `bases` are the names of the
/// tint and, where an inactive window has a gray of its own for it, of that one; `window` names the
/// color behind the controls. A color that an app replaces with its tint, but that is no shade of
/// that gray, names the style of the app itself. What is neither stays as it is:
/// rules/input/app-tint.v1.json.
export function shadesOfTint(colors, tints, { bases: [base, gray], window }) {
  const [[tint, seen]] = Object.entries(tints);
  const names = gray ? [base, gray] : [base];
  const usual = Object.fromEntries(names.map((name) => [name, { ...colors[name] }]));
  const windows = { ...colors[window] };
  for (const [token, own] of Object.entries(seen)) {
    if (token in usual || !colors[token]) continue;
    const from = (name) => SCHEMES.map((scheme) => shade(name, [usual[name][scheme], tint], [colors[token][scheme], own[scheme]], windows[scheme]));
    const shades = (gray && INACTIVE.test(token) ? [gray, base] : [base]).map(from).find((found) => found.every(Boolean));
    const { source } = colors[token];
    if (shades) colors[token] = { ...pair(seenThrough(shades, windows) ?? shades), source };
    else if (SCHEMES.every((scheme) => own[scheme] === tint)) colors[token] = { ...colors[token], author: "accentColor" };
  }
}

/// The colors of a look that the tint of an app changes: those of `own` that differ from `usual`.
/// A color that an inactive window leaves alone has no twin for it in the look, so the twin of the
/// usual look is the color itself. `noise` is by how many steps of 255 two drawings of one color
/// can differ.
export function changed(usual, own, noise = 0) {
  const pairs = Object.entries(usual).map(([token, { light, dark }]) => {
    const now = own[token] ?? own[token.replace(INACTIVE, "")];
    const same = !now || [[now.light, light], [now.dark, dark]].every(([one, other]) => one === other || (one.length === "#rrggbb".length && other.length === one.length && apart(one, other) <= noise));
    return [token, same ? undefined : { light: now.light, dark: now.dark }];
  });
  return Object.fromEntries(pairs.filter(([, pair]) => pair));
}
