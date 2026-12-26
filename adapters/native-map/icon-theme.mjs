// The icon theme of Flutter: an `Icon` without a color of its own does not take the color of the
// text around it but that of the nearest icon theme. A theme of the app sets one, a control may
// set another for some of its places, and an `IconTheme` gives its own. `icons` of
// rules/input/content.v1.json says which class does what.
import { slotIcons } from "./flutter.mts";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isGiven = (value) => value !== undefined && value !== null;
const lastName = (name) => name.split(".").at(-1);

/** Facts that an icon can have itself, from the arguments of an icon theme. */
const written = (given, rules, location) =>
  Object.entries(given)
    .filter(([name, value]) => name !== "child" && isGiven(value))
    .map(([name, value]) => ({ platform: rules.platform, path: `${rules.data}.${name}`, value, ...(rules.lengths.includes(name) ? { unit: "dp" } : {}), from: { syntax: "inline", text: rules.data, location } }));

/** What an icon theme says, in its facts and its arguments. */
function factsOf({ facts = [], arguments: { data, ...given } = {} } = {}, rules, location) {
  return [...facts, ...written({ ...given, ...data?.arguments }, rules, location)];
}
const hasColor = (facts) => facts.some(({ path, value }) => lastName(path) === "color" && isGiven(value));

/** The icon theme that a place starts with: that of the app. */
export const usualIcons = ({ usual } = {}) => usual && { look: usual, facts: [] };

/** The icon theme inside a widget, in one of the slots of its control. `nameOf` finds a class in
 * the names of a table. */
export function iconsInside(rules, node, around, { control, slot, nameOf, location }) {
  if (!rules) return;
  const root = own(rules.roots, nameOf(node.type, rules.roots));
  if (root) return { look: root, facts: factsOf(node.theme?.icons, rules, location) };
  const theme = own(rules.themes, nameOf(node.type, rules.themes));
  if (theme) {
    const facts = factsOf(node.iconTheme, rules, location);
    // A theme that is no `merge` replaces the one around it, and black is what it has without a color.
    if (theme.merges) return { ...around, facts: [...around.facts, ...facts] };
    return { facts: hasColor(facts) ? facts : [...written({ color: theme.color }, rules, location), ...facts] };
  }
  const places = own(rules.classes, nameOf(node.type, rules.classes)) ?? own(rules.controls, control && `${control.look}/${control.kind}`);
  const isOwn = places === true || places?.includes(slot);
  // The control colors its icons itself, and keeps what else the theme around it says.
  if (!isOwn) return around;
  const rule = own(own(rules.slots, control && `${control.look}/${control.kind}`), slot);
  const facts = around.facts.filter(({ path }) => !["color", "size"].includes(lastName(path)));
  return { facts: rule ? [...facts, ...slotIcons(rule, rules.data, node.facts, location)] : facts };
}

/** An icon with what its icon theme says and it does not say itself, and as `look` the look whose
 * theme colors it when neither has a color. A widget that is an icon theme keeps what it says for
 * the icons in it, as `iconTheme`: it is no style of the texts there. */
export function withIcons(rules, node, around, nameOf) {
  if (!rules || !around) return { node };
  if (own(rules.themes, nameOf(node.type, rules.themes))) {
    const { facts, arguments: { child, ...given } = {}, ...rest } = node;
    return { node: { ...rest, iconTheme: { facts, arguments: given }, ...(child === undefined ? {} : { arguments: { child } }) } };
  }
  if (!own(rules.icons, nameOf(node.type, rules.icons))) return { node };
  const said = new Set([...(node.facts ?? []).filter(({ value }) => isGiven(value)).map(({ path }) => lastName(path)), ...Object.keys(node.arguments ?? {}).filter((name) => isGiven(node.arguments[name]))]);
  const facts = around.facts.filter(({ path }) => !said.has(lastName(path)));
  const look = said.has("color") || hasColor(facts) ? undefined : around.look;
  return { node: facts.length ? { ...node, facts: [...facts, ...(node.facts ?? [])] } : node, look };
}
