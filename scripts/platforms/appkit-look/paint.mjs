// What a control paints around and on its shape: the shadows its layers cast, and the color of
// its words.
import { edgeLight } from "../glass-edge.mjs";
import { channels, near as alike, over } from "../../../target/look-tools/look-facts.cjs";
import { shadowOf } from "../soft-shadow.mjs";

export const hexByte = (value) => Math.round(value * 255).toString(16).padStart(2, "0");
const SCHEMES = ["light", "dark"];
const ORDER = ["Far", "Near"];

/// The shadows of the layers of one case, light and dark.
export const shadowsOf = (facts, id) => SCHEMES.map((scheme) => facts.case(id).scenes[scheme].shadows ?? []);

/// The shadows that the layers of a control cast in its picture `id`, as a `boxShadow`. Core
/// Animation blurs by the deviation of its curve and CSS by twice that. A shadow that only
/// one scheme has is clear in the other.
export function layerShadows(facts, token, id, seen = shadowsOf(facts, id)) {
  const [light, dark] = seen;
  const shown = light.length ? light : dark;
  if (!shown.length || shown.length > ORDER.length) throw new Error(`${id} casts ${shown.length} shadows`);
  const color = (one) => (one ? `${one.color}${hexByte(one.alpha)}` : "#00000000");
  return shown
    .map((one, at) => {
      const name = `${token}${ORDER[at]}`;
      facts.add(name, { light: color(light[at]), dark: color(dark[at]), source: "measured" });
      return `${one.x}px ${one.y}px ${2 * one.blur}px $${name}`;
    })
    .join(", ");
}

/// The disc of a round button of a window, inside a rim half a point wide.
export function lightDisc(side) {
  const [radius, top, bottom] = [side / 2 - 0.5, `${side / 2} 0.5`, `${side / 2} ${side - 0.5}`];
  return { viewBox: `0 0 ${side} ${side}`, d: `M${top}A${radius} ${radius} 0 1 1 ${bottom}A${radius} ${radius} 0 1 1 ${top}Z`, source: "drawn" };
}

/// The close, minimize and zoom buttons of a window. `token` ends the names of their colors.
export const windowLights = (facts, { glyph, side, token, from }) =>
  ["close", "minimize", "zoom"].map((name) => ({
    name,
    source: "measured",
    style: { square: side, borderRadius: side / 2, background: facts.color(`${name}${token}Rim`, from, `${name}Rim`), color: facts.color(`${name}${token}`, from, name) },
    glyph,
  }));

/// The light along the edge of a piece of glass, from the probes of its fill and its edge. In an
/// inactive window most glass loses it; a menu keeps it, and the tab of a window has less.
export function glassEdge(facts, token, id, fill, edge) {
  const read = (name, suffix) =>
    Object.fromEntries(SCHEMES.map((scheme) => [scheme, facts.probe(id, name, scheme + suffix)]).map(([scheme, value]) => [scheme, value.color ?? value]));
  const name = `${token}Light`;
  const [seen, under] = [edge, fill].map((probe) => read(probe, "-inactive"));
  if (SCHEMES.some((scheme) => !near(seen[scheme], under[scheme]))) {
    edgeLight(facts, `${name}Inactive`, seen, under);
    facts.inactive[name] = `${name}Inactive`;
  }
  return edgeLight(facts, name, read(edge, ""), read(fill, ""));
}

/// A line half a point wide along the inside of an edge. A border is at least one pixel of the layout
/// wide, which is a whole point.
export const hairline = (color) => `inset 0px 0px 0px 0.5px ${color}`;

/// The light along an edge that is as bright all round: two rings, each half a point wide.
export const rings = (outer, inner) => `inset 0px 0px 0px 0.5px ${outer}, inset 0px 0px 0px 1px ${inner}`;

/// The shadow of a wide sheet of glass, from how dark the `shadow…` probes above and below
/// it are. It fills its frame, or the rect given. A picture with a second sheet names the probes
/// of that one otherwise.
export function castShadow(facts, id, { top, bottom } = { top: 0, bottom: facts.frame(id).height }, probes = "shadow") {
  const { points, scenes } = facts.case(id);
  const dark = (name) => 1 - parseInt(scenes.light.measured[name].slice(1, 3), 16) / 255;
  const profile = Object.entries(points).filter(([name]) => name.startsWith(probes)).map(([name, { y }]) => ({ y, dark: dark(name) }));
  const { down, blur, alpha } = shadowOf(profile, { top, bottom });
  return `0px ${down}px ${blur}px 0px #000000${hexByte(alpha)}`;
}

/// The system colors that AppKit draws words in, by the look's token.
const WORDS = {
  controlText: "controlTextColor",
  disabledControlText: "disabledControlTextColor",
  secondaryLabel: "secondaryLabelColor",
  tertiaryLabel: "tertiaryLabelColor",
};

const near = (a, b) => [1, 3, 5].every((at) => Math.abs(parseInt(a.slice(at, at + 2), 16) - parseInt(b.slice(at, at + 2), 16)) <= 2);

/// The color of the words in the picture `id`: the system color that shows so on the
/// control's own fill, or the measured one, under `token`.
export function wordColor(facts, token, id, active = "") {
  const shows = (name) =>
    SCHEMES.map((scheme) => scheme + active).every((scheme) =>
      near(over(facts.colors[name][scheme.replace("-inactive", "")], facts.probe(id, "fill", scheme)), facts.probe(id, "wordColor", scheme)),
    );
  const found = Object.entries(WORDS).find(([, name]) => shows(name));
  return found ? `$${found[0]}` : facts.color(token, id, "wordColor");
}

/// A gray of the system that lets its ground through: black in the light and white in the dark, as
/// much as `token` shows over `window`. `proofs` are what probes show of it over other grounds
/// (`[case, probe, probe of the ground, suffix of the scene]`), so that it is no solid color.
export function throughGray(facts, token, window, proofs) {
  const own = facts.tokens[token];
  for (const [scheme, gray] of Object.entries({ light: "#000000", dark: "#ffffff" })) {
    const [seen, ground] = [own[scheme], window[scheme]].map((color) => channels(color)[0]);
    const share = Math.round(((seen - ground) / (channels(gray)[0] - ground)) * 255);
    const color = `${gray}${share.toString(16).padStart(2, "0")}`;
    const shown = [[own[scheme], window[scheme]], ...proofs.map(([id, name, under, suffix = ""]) => [name, under].map((one) => facts.probe(id, one, scheme + suffix)))];
    const wrong = shown.find(([one, under]) => !alike(over(color, under), one));
    if (wrong) throw new Error(`${token} is not ${color} over ${wrong[1]}, which shows ${wrong[0]}`);
    own[scheme] = color;
  }
}
