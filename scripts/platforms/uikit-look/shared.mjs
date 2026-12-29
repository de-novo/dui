// Helpers the UIKit control builders share.
import { between, byte, cornerAt, edgeLight, near, opacity, over, phonePosition, veilColor } from "../../../target/look-tools/look-facts.cjs";

export { byte, opacity, cornerAt };

/// A part that shows the text of one slot on one line.
export const text = (name, slot, style = {}) => ({ name, style: { whiteSpace: "nowrap", ...style }, slot });

/// Digits of one width, as UIKit writes a time.
export const evenDigits = { fontFeatures: { kind: "fontFeatures", settings: [{ tag: "tnum", value: 1 }] } };

/// What UIKit answers about the label that shows `words` in a case: its frame, font and color.
export function label(facts, id, words) {
  const found = facts.case(id).parts.labels.find((one) => one.text === words);
  if (!found) throw new Error(`${id} has no label ${words}`);
  return found;
}

/// The CSS weight of each system font weight the host tells apart.
export const WEIGHTS = { regular: 400, medium: 500, semibold: 600, bold: 700 };

/// The font of a label as style. The color is another matter: see `ink`.
export function font({ font: { pointSize, drawn } }) {
  if (!WEIGHTS[drawn]) throw new Error(`no CSS weight is known for a font weight: ${drawn}`);
  return { fontSize: pointSize, fontWeight: WEIGHTS[drawn] };
}

/// The system color a label draws its text in, or a token of its own when no system color has
/// its value. `own` keeps the token apart from the system color, for a text whose color an
/// inactive window leaves alone; `author` names the style with which an app replaces it.
export function ink(facts, token, { color }, { own = false, author } = {}) {
  const known = Object.entries(facts.system.tokens).find(([, one]) => one.light === color.light && one.dark === color.dark);
  if (known && !own) return `$${known[0]}`;
  facts.add(token, { ...color, source: "measured", ...(author ? { author } : {}) });
  return `$${token}`;
}

/// The font and the color of a label.
export const type = (facts, token, one) => ({ ...font(one), color: ink(facts, token, one) });

/// A part whose text can be selected, which shows while the field has the keyboard. The text keeps
/// its color.
export function selectable(facts, part) {
  facts.add("selectionTint", { light: "#0054a6", dark: "#0054a6", source: "selection", author: "accentColor" });
  facts.add("selectedText", { light: "$selectionTint/0.2", dark: "$selectionTint/0.35", source: "selection" });
  return { ...part, when: [...(part.when ?? []), { if: ["focused"], selection: { background: "$selectedText" } }] };
}

/// A glyph drawn at a measured mark, as an absolutely placed part. `from` moves its origin.
export function placed(facts, name, mark, shape, from = { x: 0, y: 0 }) {
  if (!facts.glyphs[name]) facts.glyph(name, shape);
  return { name, glyph: name, style: phonePosition(mark, from) };
}

/// What the table names as open when the host has not measured it.
export const unmeasured = (what, ...conditions) => ({
  ...(conditions.length ? { if: conditions } : {}),
  what: `${what}, which the UIKit host has not measured`,
});

/// A token for a translucent color, from what a probe shows of it over two grounds. The ground is
/// the background of the case or, as `under`, the light and the dark color that lie behind it. `id`
/// may name two cases, one for the light and one for the dark.
export function film(facts, token, over) {
  const [light, dark] = ["light", "dark"].map((scheme, at) => {
    const cases = over.map(({ id }) => facts.case(Array.isArray(id) ? id[at] : id));
    const grounds = over.map(({ under }, one) => under?.[at] ?? cases[one].given.background);
    const colors = over.map(({ name }, one) => cases[one].scenes[scheme].measured[name]);
    return between(grounds, colors.map((color) => color.color ?? color));
  });
  facts.add(token, { light, dark, source: "measured" });
  return `$${token}`;
}

/// A token for the black that dims a page, from what a probe shows of the white page of a case.
export function veil(facts, token, id, name) {
  const [light, dark] = ["light", "dark"].map((scheme) => veilColor(facts.case(id).scenes[scheme].measured[name]));
  facts.add(token, { light, dark, source: "measured" });
  return `$${token}`;
}

/// A probe of the light active picture of a case, as the scene recorded it.
export const seen = (facts, id, name, scheme = "light") => facts.case(id).scenes[scheme].measured[name];

/// A color read from the pictures as a token of its own, also when a system color has its value.
export function apart(facts, token, ...probe) {
  const { system } = facts;
  facts.system = null;
  const name = facts.color(token, ...probe);
  facts.system = system;
  return name;
}

/// The same for a see-through color of the system, which a picture shows mixed with its window: the
/// token has the color itself, so that it is right on every ground.
export function seeThrough(facts, token, system, ...probe) {
  const name = apart(facts, token, ...probe);
  const [own, color, window] = [facts.tokens[token], facts.system.tokens[system], facts.system.window];
  for (const scheme of ["light", "dark"]) if (!near(over(color[scheme], window[scheme]), own[scheme])) throw new Error(`${token} is not ${system} in the ${scheme}`);
  Object.assign(own, { light: color.light, dark: color.dark, source: color.source });
  return name;
}

/// The same for a color that stands for the tint: an app replaces it with its own. So it is apart
/// from the tint that a button dims in an inactive window.
export function tinted(facts, token, ...probe) {
  const name = apart(facts, token, ...probe);
  facts.tokens[token].author = "accentColor";
  return name;
}

/// The tint where UIKit keeps it in an inactive window. A button dims there.
export function steadyTint(facts) {
  facts.add("steadyTint", { ...facts.system.tokens.tint, source: "elementColors" });
  return "$steadyTint";
}

/// The color that an app gives this property of the control, or else the one of the look.
export const chosen = (author, color) => ({ author, else: color });

/// The light and dark colors of a color probe, to give as `under` of another color.
export const pair = (facts, id, name) => ({ light: seen(facts, id, name), dark: seen(facts, id, name, "dark") });

/// The shadow of glass, the same under a button, a field, a bar and its capsules: 8 points down
/// and as soft as glass on macOS has it. Its opacity met the pictures of eight surfaces between
/// 29 and 62 points high to about one step of 255. An inactive window has none.
function glassShadow(facts) {
  facts.add("glassShadow", { light: "#00000014", dark: "#0000000a", source: "measured" });
  facts.add("glassShadowInactive", { light: "#00000000", dark: "#00000000", source: "measured" });
  facts.inactive.glassShadow = "glassShadowInactive";
  return { boxShadow: "0px 8px 32px 0px $glassShadow" };
}

/// What glass shows around its fill: the light along its edge and its shadow.
export const glassEdge = (...light) => ({ ...edgeLight(...light), ...glassShadow(light[0]) });
