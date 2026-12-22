// Reads the cases of rules/controls/measured/appkit.v1.json for the table builders.

export const SIZES = ["mini", "small", "regular", "large", "extraLarge"];

/// Two decimals: the pictures are read at two pixels per point.
export const round = (value) => Math.round(value * 100) / 100;

export class Facts {
  constructor(measured) {
    this.cases = measured.cases;
    /// Colors read from pictures, by token, as the table's `colors` entries.
    this.tokens = {};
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
  /// member of an extent probe.
  color(token, id, name, field) {
    const read = (scheme) => {
      const value = this.probe(id, name, scheme);
      return field ? value[field] : value;
    };
    const entry = { light: read("light"), dark: read("dark"), source: "measured" };
    const known = this.tokens[token];
    if (known && (known.light !== entry.light || known.dark !== entry.dark)) {
      throw new Error(`token ${token} has two values`);
    }
    this.tokens[token] = entry;
    return `$${token}`;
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
    if (Object.keys(changed).length) entries.push({ if: [`size:${size}`], style: changed });
  }
  return { regular, entries };
}
