// The colors that Material makes from one seed color. A color is a hue and a chroma of CAM16
// (Li et al. 2017, "Comprehensive color solutions") and a tone, which is the lightness L* of
// CIELAB. material-foundation/material-color-utilities (Apache-2.0) defines the viewing
// conditions, the palettes and the tone of each role; `tonal` of rules/input/theme-colors.v1.json
// has these facts. Where a chroma is not possible at a tone, the strongest possible one is taken.
const radians = (degrees) => (degrees * Math.PI) / 180;
const turned = (degrees) => ((degrees % 360) + 360) % 360;
const times = (matrix, [x, y, z]) => matrix.map(([a, b, c]) => a * x + b * y + c * z);

function inverted([[a, b, c], [d, e, f], [g, h, i]]) {
  const size = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
  const rows = [
    [e * i - f * h, c * h - b * i, b * f - c * e],
    [f * g - d * i, a * i - c * g, c * d - a * f],
    [d * h - e * g, b * g - a * h, a * e - b * d],
  ];
  return rows.map((row) => row.map((value) => value / size));
}

const XYZ_OF_RGB = [
  [0.41233895, 0.35762064, 0.18051042],
  [0.2126, 0.7152, 0.0722],
  [0.01932141, 0.11916382, 0.95034478],
];
const CONES_OF_XYZ = [
  [0.401288, 0.650173, -0.051461],
  [-0.250268, 1.204414, 0.045854],
  [-0.002079, 0.048952, 0.953127],
];
const RGB_OF_XYZ = inverted(XYZ_OF_RGB);
const XYZ_OF_CONES = inverted(CONES_OF_XYZ);
const WHITE = [95.047, 100, 108.883];

const luminanceOf = (tone) => 100 * (tone > 8 ? ((tone + 16) / 116) ** 3 : (tone * 27) / 24389);
const linearOf = (byte) => {
  const share = byte / 255;
  return 100 * (share <= 0.040449936 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4);
};
const byteOf = (linear) => {
  const share = linear / 100;
  const coded = share <= 0.0031308 ? share * 12.92 : 1.055 * share ** (1 / 2.4) - 0.055;
  return Math.min(255, Math.max(0, Math.round(coded * 255)));
};

// A screen under average light: the surround is average (c = 0.69, Nc = F = 1), the
// background has the tone 50 and the adapting light is a fifth of a white at 200 lux.
const VIEW = (() => {
  const light = (200 / Math.PI) * (luminanceOf(50) / 100);
  const degree = Math.min(1, Math.max(0, 1 - Math.exp((-light - 42) / 92) / 3.6));
  const cones = times(CONES_OF_XYZ, WHITE);
  const gains = cones.map((cone) => (degree * 100) / cone + 1 - degree);
  const k = 1 / (5 * light + 1);
  const level = 0.2 * k ** 4 * 5 * light + 0.1 * (1 - k ** 4) ** 2 * Math.cbrt(5 * light);
  const ratio = luminanceOf(50) / WHITE[1];
  const induction = 0.725 / ratio ** 0.2;
  const view = { gains, level, induction, exponent: 0.69 * (1.48 + Math.sqrt(ratio)), purity: (1.64 - 0.29 ** ratio) ** 0.73 };
  const [r, g, b] = responses(view, cones);
  return { ...view, white: (2 * r + g + b / 20) * induction };
})();

/** What the cones answer to the light, after they are used to the white around it. */
function responses({ gains, level }, cones) {
  return cones.map((cone, index) => {
    const part = ((level * Math.abs(cone * gains[index])) / 100) ** 0.42;
    return (Math.sign(cone) * 400 * part) / (part + 27.13);
  });
}

const eccentricity = (hue) => (Math.cos(radians(hue) + 2) + 3.8) / 4;

/** The hue of a color `[red, green, blue]` in degrees. */
export function hueOf(rgb) {
  const [r, g, b] = responses(VIEW, times(CONES_OF_XYZ, times(XYZ_OF_RGB, rgb.map(linearOf))));
  return turned((Math.atan2((r + g - 2 * b) / 9, (11 * r - 12 * g + b) / 11) * 180) / Math.PI);
}

/** The chroma of a color `[red, green, blue]`. */
export function chromaOf(rgb) {
  const [r, g, b] = responses(VIEW, times(CONES_OF_XYZ, times(XYZ_OF_RGB, rgb.map(linearOf))));
  const strength = Math.hypot((11 * r - 12 * g + b) / 11, (r + g - 2 * b) / 9);
  const share = (50000 / 13) * VIEW.induction * eccentricity(hueOf(rgb));
  const saturation = (share * strength) / (r + g + (21 * b) / 20 + 0.305);
  const lightness = Math.max(0, ((2 * r + g + b / 20) * VIEW.induction) / VIEW.white) ** VIEW.exponent;
  return saturation ** 0.9 * VIEW.purity * Math.sqrt(lightness);
}

/** The light of a color with this lightness J, chroma and hue. */
function lightOf(lightness, chroma, hue) {
  const root = Math.sqrt(lightness / 100);
  const strength = root === 0 ? 0 : (chroma / (root * VIEW.purity)) ** (1 / 0.9);
  const [cos, sin] = [Math.cos(radians(hue)), Math.sin(radians(hue))];
  const achromatic = (VIEW.white * (lightness / 100) ** (1 / VIEW.exponent)) / VIEW.induction;
  const share = (50000 / 13) * VIEW.induction * eccentricity(hue);
  const saturation = (23 * (achromatic + 0.305) * strength) / (23 * share + 11 * strength * cos + 108 * strength * sin);
  const [a, b] = [saturation * cos, saturation * sin];
  const answers = [
    (460 * achromatic + 451 * a + 288 * b) / 1403,
    (460 * achromatic - 891 * a - 261 * b) / 1403,
    (460 * achromatic - 220 * a - 6300 * b) / 1403,
  ];
  const cones = answers.map((answer, index) => {
    const part = Math.max(0, (27.13 * Math.abs(answer)) / (400 - Math.abs(answer)));
    return ((Math.sign(answer) * 100) / VIEW.level) * part ** (1 / 0.42) / VIEW.gains[index];
  });
  return times(XYZ_OF_CONES, cones);
}

/** The middle of the range in which `isBelow` changes from true to false. */
function edge(low, high, isBelow) {
  for (let step = 0; step < 32; step += 1) {
    const middle = (low + high) / 2;
    if (isBelow(middle)) low = middle;
    else high = middle;
  }
  return low;
}

function linearColor(hue, chroma, luminance) {
  const lightness = edge(0, 100, (value) => lightOf(value, chroma, hue)[1] < luminance);
  return times(RGB_OF_XYZ, lightOf(lightness, chroma, hue));
}

const isShown = (linear) => linear.every((value) => value > -1e-6 && value < 100 + 1e-6);

/** The color `[red, green, blue]` of a hue, a chroma and a tone. */
export function tonalColor(hue, chroma, tone) {
  const luminance = luminanceOf(tone);
  if (chroma < 1e-4 || tone < 1e-4 || tone > 99.9999) return Array(3).fill(byteOf(luminance));
  const whole = linearColor(hue, chroma, luminance);
  if (isShown(whole)) return whole.map(byteOf);
  const most = edge(0, chroma, (value) => isShown(linearColor(hue, value, luminance)));
  return linearColor(hue, most, luminance).map(byteOf);
}

/** The hue and the chroma of each palette that a style of scheme makes from a hue. */
function palettes(hue, style, usual) {
  return Object.fromEntries(
    Object.entries({ ...usual, ...style }).map(([name, { hue: own, turn = 0, turns, chroma }]) => {
      const by = turns ? (turns.find(({ after, before }) => hue > after && hue < before)?.turn ?? 0) : turn;
      return [name, { hue: own ?? turned(hue + by), chroma }];
    }),
  );
}

/** Every role of the scheme that Material makes from a seed color, as `[red, green, blue]`.
 * `undefined` for a style that `facts` does not have. */
export function tonalScheme(seed, { style = "tonalSpot", scheme = "light" }, facts) {
  if (!Object.hasOwn(facts.styles, style)) return;
  const made = palettes(hueOf(seed), facts.styles[style], facts.usual);
  return Object.fromEntries(
    Object.entries(facts.roles).map(([role, { of, light, dark }]) => {
      const { hue, chroma } = made[of];
      return [role, tonalColor(hue, chroma, scheme === "dark" ? dark : light)];
    }),
  );
}
