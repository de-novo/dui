// Names the colors Compose answers with the Material 3 tokens they are: a color whose light
// and dark values are those of one scheme color, at one alpha, is written `$name` or
// `$name/alpha`, as the look tables write colors.

const channels = (hex) => [1, 3, 5].map((at) => hex.slice(at, at + 2)).join("");
const alpha = (hex) => (hex.length === 9 ? parseInt(hex.slice(7, 9), 16) / 255 : 1);
const TRANSPARENT = "#00000000";
/// Roles Material 3 keeps only for older apps, which have the values of the surface roles:
/// a color both give is named by the surface role.
const LEGACY = new Set(["background", "onBackground", "surfaceVariant"]);

export class Tokens {
  /// `colors` are the scheme colors of the look the table extends, by name.
  constructor(colors) {
    const entries = Object.entries(colors);
    /// The colors of the table itself, by name.
    this.table = {};
    this.colors = [...entries.filter(([name]) => !LEGACY.has(name)), ...entries.filter(([name]) => LEGACY.has(name))];
  }

  /// The token of a color given in light and dark. A color no scheme color gives, such as one
  /// Compose composites over the surface itself, becomes a color of the table called `name`;
  /// without a name it is an error.
  of({ light, dark }, name) {
    if (alpha(light) === 0 && alpha(dark) === 0) return TRANSPARENT;
    if (alpha(light) !== alpha(dark)) throw new Error(`${light} and ${dark} differ in alpha`);
    const found = this.colors.find(
      ([, color]) => channels(color.light) === channels(light) && channels(color.dark ?? color.light) === channels(dark),
    );
    if (!found && name) return this.own(name, { light, dark });
    if (!found) throw new Error(`no token is ${light} in light and ${dark} in dark`);
    const opacity = Math.round(alpha(light) * 100) / 100;
    return opacity === 1 ? `$${found[0]}` : `$${found[0]}/${opacity}`;
  }

  own(name, { light, dark }) {
    const known = this.table[name];
    if (known && (known.light !== light || known.dark !== dark)) throw new Error(`color ${name} has two values`);
    this.table[name] = { light, dark, source: "measured" };
    return `$${name}`;
  }
}
