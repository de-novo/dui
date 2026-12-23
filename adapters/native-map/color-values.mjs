// Colors as text, and as the cone responses of Oklab.

const byte = (n) =>
  Math.round(Math.min(255, Math.max(0, n)))
    .toString(16)
    .padStart(2, "0");

/** A recorded color, four numbers up to 255 or a hex text, as `#rrggbbaa`. */
export function color(value) {
  if (Array.isArray(value) && value.length === 4 && value.every(Number.isFinite))
    return "#" + value.map(byte).join("");
  if (typeof value === "string" && /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value))
    return (value.length === 7 ? value + "ff" : value).toLowerCase();
  return undefined;
}

// CSS Color 4 §10.3 and §18: sRGB to linear light and to the cone responses, whose cube roots
// Oklab turns into its axes. Mixing the roots is mixing in Oklab.
// https://www.w3.org/TR/css-color-4/#color-conversion-code
const decode = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const encode = (c) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
const by = (rows, values) =>
  rows.map((row) => row.reduce((sum, cell, at) => sum + cell * values[at], 0));

const LIGHT_TO_CONES = [
  [0.4122214708, 0.5363325363, 0.0514459929],
  [0.2119034982, 0.6806995451, 0.1073969566],
  [0.0883024619, 0.2817188376, 0.6299787005],
];
const CONES_TO_LIGHT = [
  [4.0767416621, -3.3077115913, 0.2309699292],
  [-1.2684380046, 2.6097574011, -0.3413193965],
  [-0.0041960863, -0.7034186147, 1.707614701],
];

/** `[red, green, blue]` from 0 to 1 as the cube roots of the cone responses. */
export const toCones = (rgb) => by(LIGHT_TO_CONES, rgb.map(decode)).map(Math.cbrt);

/** The roots as `[red, green, blue]`, outside 0 to 1 for a color sRGB does not have. */
export const fromCones = (roots) =>
  by(
    CONES_TO_LIGHT,
    roots.map((root) => root ** 3),
  ).map((light) => encode(Math.max(0, light)));
