// What the builders of the `android-material` look share. A builder takes the `material3` entry
// of its kind, or the one of `compose` where the library draws the newer shape, and changes
// what the host measured.
import { clone, extend, part } from "../compose-look/entries.mjs";

export { clone, extend, part };
export const rule = (conditions, style) => ({ if: conditions, style });
export const amount = (times, plus) => ({ times, percent: 100, plus });
const near = (a, b) => Math.abs(a - b) <= 0.5;

/// The round highlight around a mark in one state.
export const halo = (name, only, background, at) => ({
  name,
  only,
  style: {
    position: "absolute",
    ...at,
    square: 40,
    borderRadius: 9999,
    background,
  },
});

/// `value`, once the host's own number is within a device pixel of it.
export function agrees(value, measured, what) {
  if (!near(value, measured)) throw new Error(`${what} is ${measured}, not ${value}`);
  return value;
}

/// Whether a text keeps room for the tallest glyphs of its font. A view of text does; a chip and
/// a field draw their text themselves and do not. A line of Roboto is 1.17 of its size high, and
/// 1.33 with that room.
export const paddingOf = ({ frame, font }) => (frame.height / font.size > 1.25 ? "font-extents" : "none");

/// Gives every part of an entry whose name is in `names` more style.
export function restyle(root, names, style) {
  for (const name of names) {
    const found = part(root, name);
    found.style = { ...found.style, ...style };
  }
}

/// A name under a picture, or in a tab, is a view of its own: it starts at a device pixel and
/// centers its line, where the text of a button is centered in the whole button.
export const OWN_VIEW = { textAlign: "center" };

/// A chip draws its text itself, where the text falls, and is no view of text.
export const SELF_DRAWN = { pixelSnapping: "auto" };
