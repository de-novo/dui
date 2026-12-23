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

/// Leaves the parts of the `material3` entry to its other variants and adds `parts`, whose
/// root takes nothing from it.
export function withVariants(entry, variants, reset, parts) {
  return extend(entry, ({ root }) => {
    const others = root.parts.map((one) => ({ ...one, only: [`!variant:${variants}`, ...(one.only ?? [])] }));
    root.parts = [...others, ...parts];
    (root.when ??= []).push({ if: [`variant:${variants}`], style: reset });
  });
}

/// A size the host recorded for one case, the same in both schemes.
export const size = (facts, id, pick) => answer(facts, id, pick).light;

/// The frame of a named part of a case.
export function frame(facts, id, name) {
  const found = facts.cases[id]?.parts?.frames?.[name];
  if (!found) throw new Error(`no measured frame ${name} of ${id}`);
  return found;
}

/// The text style of the look for a recorded one: the one of its size and line height, and of
/// its weight when there is one, with what Compose gives it otherwise.
export function styled(base, text) {
  const like = (keys) => Object.entries(base.text).find(([, { style }]) => keys.every((key) => style[key] === text[key]));
  const found = like(["fontSize", "lineHeight", "fontWeight"]) ?? like(["fontSize", "lineHeight"]);
  if (!found) throw new Error(`no text style has ${text.fontSize}/${text.lineHeight}`);
  const [type, { style }] = found;
  return { type, style: Object.fromEntries(["fontWeight", "letterSpacing"].filter((key) => style[key] !== text[key]).map((key) => [key, text[key]])) };
}

/// The text style and the frame of the first text of a case.
export function typeOf(base, facts, id) {
  const { text, frame } = facts.cases[id].parts.labels[0];
  return { frame, ...styled(base, text) };
}

/// The first text or box a composable of a case describes that `pick` takes.
export function described(facts, id, pick) {
  const found = facts.cases[id]?.parts?.described?.find(pick);
  if (!found) throw new Error(`${id} describes no such part`);
  return found;
}

/// The middle of the parent, `plus` dp further.
export const middle = (plus) => ({ kind: "lengthExpression", expression: { kind: "sum", terms: [{ kind: "dimension", value: 50, unit: "percent" }, { kind: "dimension", value: plus, unit: "dp" }] } });

/// The shadow of an elevation in dp, as the `material3` look draws it. An elevated button
/// stands at 1 dp.
export function shadow(base, elevation) {
  if (elevation === 0) return "none";
  if (elevation !== 1) throw new Error(`no shadow of ${elevation} dp`);
  return base.controls.button.root.when.find((rule) => rule.if.join() === "variant:elevated").style.boxShadow;
}
