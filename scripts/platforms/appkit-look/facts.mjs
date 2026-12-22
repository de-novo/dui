// Reads the cases of rules/controls/measured/appkit.v1.json for the table builders.

export const SIZES = ["mini", "small", "regular", "large", "extraLarge"];

/// The model's name of an `NSControl.ControlSize`: `extraLarge` is `extra-large`.
export const sizeName = (size) => size.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

/// Two decimals: the pictures are read at two pixels per point.
export const round = (value) => Math.round(value * 100) / 100;

export class Facts {
  constructor(measured) {
    this.cases = measured.cases;
    /// Colors read from pictures, by token, as the table's `colors` entries.
    this.tokens = {};
    /// Token to the token that replaces it in an inactive window.
    this.inactive = {};
    /// Shapes drawn from measured marks, by name.
    this.glyphs = {};
  }

  glyph(name, shape) {
    if (this.glyphs[name]) throw new Error(`two glyphs are called ${name}`);
    this.glyphs[name] = shape;
  }

  case(id) {
    const found = this.cases[id];
    if (!found) throw new Error(`no measured case ${id}`);
    return found;
  }

  frame(id) {
    return this.case(id).geometry.frame;
  }

  cell(id) {
    return this.case(id).cell;
  }

  /// Where a field draws its words, measured in the light active picture: `x` from the
  /// frame's left, the system color it draws them in, and whether they are the string or
  /// the placeholder.
  text(id) {
    const found = this.case(id).scenes.light?.text;
    return found && { x: round(found.x), color: found.color, shows: found.shows };
  }

  /// A probe of the picture in the active window of one scheme, its numbers to two
  /// decimals.
  probe(id, name, scheme = "light") {
    const value = this.case(id).scenes[scheme]?.measured?.[name];
    if (value === undefined) throw new Error(`${id} has no ${name} in ${scheme}`);
    if (typeof value === "number") return round(value);
    if (value && typeof value === "object" && !Array.isArray(value)) {
      return Object.fromEntries(
        Object.entries(value).map(([key, one]) => [key, typeof one === "number" ? round(one) : one]),
      );
    }
    return value;
  }

  /// A color token read from the light and dark pictures of a case. `field` picks one
  /// member of an extent probe. When the pictures in an inactive window show another
  /// color, a second token `<token>Inactive` holds it.
  color(token, id, name, field) {
    const read = (scheme) => {
      const value = this.probe(id, name, scheme);
      return field ? value[field] : value;
    };
    const entry = (suffix) => ({ light: read(`light${suffix}`), dark: read(`dark${suffix}`), source: "measured" });
    this.add(token, entry(""));
    const inactive = entry("-inactive");
    if (inactive.light !== this.tokens[token].light || inactive.dark !== this.tokens[token].dark) {
      this.add(`${token}Inactive`, inactive);
      this.inactive[token] = `${token}Inactive`;
    }
    return `$${token}`;
  }

  add(token, entry) {
    const known = this.tokens[token];
    if (known && (known.light !== entry.light || known.dark !== entry.dark)) {
      throw new Error(`token ${token} has two values`);
    }
    this.tokens[token] = entry;
  }
}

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
