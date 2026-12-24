// Reads the cases a reference host measured (rules/controls/measured/<host>.v1.json) for the
// builders of a look table: probes, colors read from pictures, and shapes drawn from marks.

/// Two decimals: the pictures are read at two pixels per point.
export const round = (value) => Math.round(value * 100) / 100;

/// Red, green, blue and alpha of a color, from 0 to 255.
export const channels = (hex) => [1, 3, 5, 7].map((at) => (at < hex.length ? parseInt(hex.slice(at, at + 2), 16) : 255));

/// `color` painted over the opaque `under`, as #rrggbb.
export function over(color, under) {
  const [r, g, b, a] = channels(color);
  const base = channels(under);
  const mix = [r, g, b].map((value, at) => Math.round((value * a + base[at] * (255 - a)) / 255));
  return `#${mix.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

/// Whether two opaque colors differ by at most 2 in every channel.
export const near = (a, b) => channels(a).every((value, at) => Math.abs(value - channels(b)[at]) <= 2);

export class Facts {
  /// `system`, when given, holds the host's system colors by token (`tokens`) and the window
  /// color they are painted over (`window`), each with `light` and `dark`: a color read from
  /// a picture that one of them gives is written as that token.
  constructor(measured, system) {
    this.cases = measured.cases;
    /// The host's system colors as it read them, by name.
    this.colors = measured.colors;
    /// How much wider the platform sets each letter of a font size, where it does.
    this.spacing = measured.system?.spacing ?? {};
    this.system = system;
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
  /// With `system`, a color that a system token gives over `under` (light and dark colors;
  /// the window when absent) in active and inactive windows alike is written as that token.
  /// With `inactive: false` the pictures of an inactive window are not read.
  color(token, id, name, field, under, { inactive: readInactive = true } = {}) {
    const read = (scheme) => {
      const value = this.probe(id, name, scheme);
      return field ? value[field] : value;
    };
    const entry = (suffix) => ({ light: read(`light${suffix}`), dark: read(`dark${suffix}`), source: "measured" });
    const active = entry("");
    const inactive = readInactive ? entry("-inactive") : active;
    const steady = inactive.light === active.light && inactive.dark === active.dark;
    const system = steady && this.systemToken(active, under);
    if (system) return `$${system}`;
    const known = token in this.tokens;
    this.add(token, active);
    const changes = inactive.light !== active.light || inactive.dark !== active.dark;
    // A token keeps one color in an inactive window: a second control that dims differently
    // needs its own token.
    if (known && changes !== Boolean(this.inactive[token])) {
      throw new Error(`token ${token} has two inactive values`);
    }
    if (changes) {
      this.add(`${token}Inactive`, inactive);
      this.inactive[token] = `${token}Inactive`;
    }
    return `$${token}`;
  }

  /// A color token of its own name from the light and dark pictures of a case, whether a color of the
  /// system looks like it or not: for a color that parts of the look name themselves.
  named(token, id, name, field) {
    const [light, dark] = ["light", "dark"].map((scheme) => this.probe(id, name, scheme)).map((value) => (field ? value[field] : value));
    this.add(token, { light, dark, source: "measured" });
    return `$${token}`;
  }

  /// The first system token that, painted over `under`, shows `seen` in both schemes.
  systemToken(seen, under) {
    if (!this.system) return null;
    const base = under ?? this.system.window;
    const found = Object.entries(this.system.tokens).find(
      ([, color]) => near(over(color.light, base.light), seen.light) && near(over(color.dark, base.dark), seen.dark),
    );
    return found?.[0] ?? null;
  }

  add(token, entry) {
    const known = this.tokens[token];
    if (known && (known.light !== entry.light || known.dark !== entry.dark)) {
      throw new Error(`token ${token} has two values`);
    }
    this.tokens[token] = entry;
  }
}
