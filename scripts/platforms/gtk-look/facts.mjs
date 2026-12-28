// The measured cases of the GTK host for the builders of the `adwaita` look. A builder writes a
// color the way the table does (`$text/0.1`, `#ffffff/0.1 over $accent`) and names the place in
// a picture that shows it; a color that the picture does not show is an error, so the table
// cannot drift from what GTK drew.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { nodesOf } from "./probes.mjs";

const SCHEMES = ["light", "dark"];
/// How far a painted channel may lie from the color of the table: a picture holds whole
/// bytes, and a channel read through an opacity is rounded twice.
const ROUNDING = 2;

const channels = (hex) => [1, 3, 5, 7].map((at) => (at < hex.length ? parseInt(hex.slice(at, at + 2), 16) / 255 : 1));

/// `top` over `under`, both as channels of 0 to 1.
function over([tr, tg, tb, ta], [ur, ug, ub, ua]) {
  const alpha = ta + ua * (1 - ta);
  if (alpha === 0) return [0, 0, 0, 0];
  const mix = (t, u) => (t * ta + u * ua * (1 - ta)) / alpha;
  return [mix(tr, ur), mix(tg, ug), mix(tb, ub), alpha];
}

export class Facts {
  constructor(measured, colors) {
    this.cases = measured.cases;
    this.colors = colors;
  }

  case(id) {
    const found = this.cases[id];
    if (!found) throw new Error(`no measured case ${id}`);
    return found;
  }

  size(id) {
    return this.case(id).geometry.frame;
  }

  /// The frame of the `at`th node of this name.
  node(id, name, at = 0) {
    const frame = nodesOf(this.case(id), name).at(at);
    if (!frame) throw new Error(`${id} has no node ${name}`);
    return frame;
  }

  /// The frame and the font of the `at`th text.
  label(id, at = 0) {
    return this.case(id).parts.labels[at];
  }

  font(id, at = 0) {
    const { size, weight } = this.label(id, at).font;
    return { fontSize: size, fontWeight: weight };
  }

  /// What a probe read in one scene.
  probe(id, name, scene = "light") {
    const value = name.split(".").reduce((found, key) => found?.[key], this.case(id).scenes[scene]?.measured);
    if (value === undefined) throw new Error(`${id} has no ${name} in ${scene}`);
    return value;
  }

  /// A radius to the half point: the pictures are read at two pixels per point.
  radius(id, name = "radius") {
    return Math.round(this.probe(id, name) * 2) / 2;
  }

  /// The channels of a color of the table in one scheme.
  resolve(color, scheme) {
    const [top, ...under] = color.split(" over ");
    if (under.length) {
      return over(this.resolve(top, scheme), this.resolve(under.join(" over "), scheme));
    }
    const [base, opacity = "1"] = color.split("/");
    if (base.startsWith("$") && !this.colors[base.slice(1)]) throw new Error(`no color ${base}`);
    const [r, g, b, a] = channels(base.startsWith("$") ? this.colors[base.slice(1)][scheme] : base);
    return [r, g, b, a * Number(opacity)];
  }

  /// Whether a color shows as this paint: opacity and the light it adds, each within the
  /// rounding.
  shows(color, paint, scheme) {
    const [want, seen] = [this.resolve(color, scheme), channels(paint)];
    const light = ([r, g, b, a]) => [r * a, g * a, b * a, a];
    return light(want).every((value, at) => Math.abs(value - light(seen)[at]) * 255 <= ROUNDING);
  }

  /// `color`, once the pictures of the case show it at `name` in both schemes. `opacity` is
  /// that of the whole control, and `ground` what an opaque picture has below.
  paint(id, name, color, { opacity = 1, ground, inactive = false } = {}) {
    for (const scheme of SCHEMES) {
      const seen = this.probe(id, name, inactive ? `${scheme}-inactive` : scheme);
      let shown = opacity === 1 ? color : this.faded(color, opacity, scheme);
      if (ground) shown = `${shown} over ${ground}`;
      if (!this.shows(shown, seen, scheme)) {
        throw new Error(`${id} shows ${seen} at ${name} in ${scheme}, not ${color}`);
      }
    }
    return color;
  }

  faded(color, opacity, scheme) {
    const [r, g, b, a] = this.resolve(color, scheme);
    return `#${[r, g, b, a * opacity].map((value) => Math.round(value * 255).toString(16).padStart(2, "0")).join("")}`;
  }

  /// The opacity of a whole text or icon in `color`, once the picture shows its strongest ink
  /// at that opacity in both schemes, over what the control paints below it.
  dims(id, color, opacity) {
    for (const scheme of SCHEMES) {
      const [seen, below] = [this.probe(id, "strength", scheme), channels(this.probe(id, "fill", scheme))[3]];
      const want = this.resolve(color, scheme)[3] * opacity;
      const shown = want + below * (1 - want);
      if (Math.abs(seen - shown) * 255 > ROUNDING) throw new Error(`${id} shows its ink at ${seen} in ${scheme}, not ${round(shown)}`);
    }
    return opacity;
  }

  /// `$token/share` for a paint that is a token at some opacity.
  share(id, name, token = "text") {
    const [seen, full] = [channels(this.probe(id, name, "dark"))[3], this.resolve(`$${token}`, "dark")[3]];
    return this.paint(id, name, `$${token}/${round(seen / full)}`);
  }

  /// The text color of the `at`th node called `node`, as GTK's API answers it.
  ink(id, node, color, at = 0, inactive = false) {
    const index = this.case(id).parts.nodes.map(({ name }, place) => [name, place]).filter(([name]) => name === node).at(at)[1];
    for (const scheme of SCHEMES) {
      const { colors } = this.case(id).scenes[inactive ? `${scheme}-inactive` : scheme];
      const seen = (colors ?? this.case(id).scenes.light.colors)[index];
      if (!this.shows(color, seen, scheme)) throw new Error(`${id} draws ${node} in ${seen} in ${scheme}, not ${color}`);
    }
    return color;
  }
}
