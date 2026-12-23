// What every builder of the `compose` look uses: the values the host recorded, and the entry of
// the look a kind starts from.

export const clone = (value) => JSON.parse(JSON.stringify(value));

/// What the host recorded for one case, in light and dark: `pick` reads one value of the
/// recorded style.
export function answer(facts, id, pick) {
  const style = (scheme) => {
    const found = facts.cases[id]?.scenes[scheme]?.measured?.style;
    if (!found) throw new Error(`no measured style of ${id} in ${scheme}`);
    return pick(found);
  };
  return { light: style("light"), dark: style("dark") };
}

/// The part called `name` anywhere in an entry.
export function part(root, name) {
  const find = (one) => (one.name === name ? one : (one.parts ?? []).map(find).find(Boolean));
  const found = find(root);
  if (!found) throw new Error(`no part ${name}`);
  return found;
}

export function extend(base, add) {
  const entry = clone(base);
  entry.source = "measured";
  add(entry);
  return entry;
}

/// A size the host recorded for one case, the same in both schemes.
export const size = (facts, id, pick) => answer(facts, id, pick).light;

/// The frame of a named part of a case.
export function frame(facts, id, name) {
  const found = facts.cases[id]?.parts?.frames?.[name];
  if (!found) throw new Error(`no measured frame ${name} of ${id}`);
  return found;
}

/// The text style of the look for a text the host laid out: the one of its size, line height
/// and weight, with the letter spacing Compose gives it when that is another.
export function typeOf(base, facts, id) {
  const { text, frame } = facts.cases[id].parts.labels[0];
  const found = Object.entries(base.text).find(([, { style }]) => ["fontSize", "lineHeight", "fontWeight"].every((key) => style[key] === text[key]));
  if (!found) throw new Error(`no text style is that of ${id}`);
  const [type, { style }] = found;
  return { type, frame, style: style.letterSpacing === text.letterSpacing ? {} : { letterSpacing: text.letterSpacing } };
}

/// The shadow of an elevation in dp, as the `material3` look draws it. An elevated button
/// stands at 1 dp.
export function shadow(base, elevation) {
  if (elevation === 0) return "none";
  if (elevation !== 1) throw new Error(`no shadow of ${elevation} dp`);
  return base.controls.button.root.when.find((rule) => rule.if.join() === "variant:elevated").style.boxShadow;
}
