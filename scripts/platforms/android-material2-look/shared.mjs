// What the builders of the `android-material2` look share.
import { rule } from "../android-material-look/shared.mjs";

export { OWN_VIEW, SELF_DRAWN, agrees, clone, extend, halo, part, restyle, rule } from "../android-material-look/shared.mjs";

export const ROUND = 9999;

/// The layers that the states put over a ground, in the color of what stands on it. Under a
/// finger the ripple is at its full strength in the middle and a little fainter at the edge.
export const layers = (ink, { hovered, pressed, focused }, style = {}) =>
  [
    ["hover", ["hovered", "!disabled", "!pressed", "!focused"], hovered],
    ["press", ["pressed", "!disabled"], pressed],
    ["focus", ["focused", "!disabled", "!pressed"], focused],
  ].map(([name, only, share]) => ({
    name,
    only,
    style: { inset: 0, borderRadius: "inherit", background: `${ink}/${share}`, ...style },
  }));

/// How opaque the layers are on a colored ground, and on none.
export const ON_COLOR = { hovered: 0.08, pressed: 0.2, focused: 0.24 };
export const ON_SURFACE = { hovered: 0.04, pressed: 0.1, focused: 0.12 };

/// The colors of layers on `variants` alone.
export const recolored = (parts, variants, ink, shares) => {
  const names = { hover: shares.hovered, press: shares.pressed, focus: shares.focused };
  for (const one of parts.filter(({ name }) => name in names))
    (one.when ??= []).push(rule([variants].flat(), { background: `${ink}/${names[one.name]}` }));
};

/// A text that stays on one line.
export const text = (name, type, style = {}) => ({
  name,
  type,
  slot: name,
  style: { whiteSpace: "nowrap", ...style },
});
export const icon = (square, name = "icon") => ({ name, slot: name, style: { square } });

/// Runs `check` on the pictures of every state in `ids`.
export const layered = (facts, checks) => {
  for (const [id, name, color] of checks) facts.paint(id, name, color);
};
