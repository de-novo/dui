// Arguments that a widget leaves to the theme it stands in: `themes` of
// rules/input/content.v1.json. The nearest theme of the app and the nearest theme of the kind
// of widget decide, and what the widget says itself is stronger than both.
import { isDeepStrictEqual } from "node:util";
import { resolve } from "./style-resolution.mjs";
import { adapted } from "./flutter.mts";
import { colorPairs } from "./theme-colors.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const given = (object, key) => own(object, key) ?? undefined;
const listed = (value) => (value === undefined ? [] : [value].flat());

// Keep even an explicitly omitted member distinct from a missing key.
// A reference belongs to this call and never stores a callback in the cache.
function handles() {
  const refs = [];
  const ref = (value) => ({ id: refs.push(value) - 1, absent: value == null, word: typeof value === "string" ? value : undefined });
  const hold = (args) => Object.fromEntries(Object.entries(args ?? {}).map(([k, v]) => [k, ref(v)]));
  const restore = (out) => Object.fromEntries(Object.entries(out).map(([k, item]) => [k, item.id === undefined ? item.usual : refs[item.id]]));
  return { ref, hold, restore };
}

function dataOf(value, outer, root = {}, defaults) {
  const { hold, ref, restore } = handles();
  return restore(resolve("part", {
    as: root.as, node: ref(value), said: hold(value.arguments), outer: hold(outer), merge: value.type.endsWith(".copyWith"), defaults,
  }));
}

function unread(name, theme, read, known, extra = {}) {
  const facts = Object.fromEntries(Object.keys(theme).map((k) => [k, { usual: extra.usual && own(extra.usual, k) === theme[k] }]));
  return resolve("unread", { name, theme: facts, read, known, as: extra.as, argument: extra.argument, unread: extra.unread, taken: extra.taken });
}

const without = (args, names) => Object.fromEntries(Object.entries(args).filter(([name]) => !names.includes(name)));

const sameFacts = (one, other, names) => isDeepStrictEqual(without(one, names), without(other, names));

/** The app's theme in a widget that sets one, and the other arguments of that widget. In a rule
 * with `as` the argument is not a whole theme but that member of one. */
function appTheme(rules, root, args, scope) {
  if (root.beside) return besideTheme(rules, root, args, scope);
  const { name, other: dual } = resolve("root", { root, mode: given(args, root.mode), dark: isNode(given(args, root.dark)) });
  const value = given(args, name) ?? usualData(root);
  if (!isNode(value)) return { args, scope };
  const read = (value, around) => {
    const theme = dataOf(value, scope.theme, root, rules.defaults);
    return { theme, looks: around.map((one) => rules.colors?.of(theme, value.type, one)).filter(Boolean) };
  };
  // A copy of a theme that is there for both schemes changes both of them.
  const { theme, looks } = read(value, scope.looks ?? [undefined]);
  const colorNames = looks[0]?.read ?? [];
  const other = dual ? read(args[root.dark], [undefined]) : undefined;
  const isRead = !other || sameFacts(theme, other.theme, [...colorNames, ...(other.looks[0]?.read ?? [])]);
  const all = [...looks, ...(other?.looks ?? [])];
  // A theme of the second design that is there already stays.
  const brought = scope.beside ?? rules.colors?.inside(theme, all);
  const rest = without(args, isRead ? [root.data, root.dark, root.mode] : [name]);
  const unknown = unread(name, theme, colorNames, rules.known, {
    as: root.as, usual: rules.usual ?? {}, taken: rules.taken, argument: brought?.argument, unread: brought?.unread,
  });
  return { args: rest, scope: { ...scope, theme, looks: all, isOwn: true, beside: brought }, unknown };
}

const usualData = ({ usual }) => usual && { type: usual, arguments: {} };

/** The theme of the second design of a platform. The widgets of the first one follow it where
 * no theme of their own is around them. */
function besideTheme(rules, root, args, scope) {
  const value = given(args, root.data) ?? usualData(root);
  if (!isNode(value)) return { args, scope };
  const theme = dataOf(value, scope.beside?.theme);
  const { looks, read } = rules.colors.beside(theme, value.type.endsWith(".copyWith") ? scope.beside?.looks : undefined);
  const unknown = unread(root.data, value.arguments ?? {}, read, rules.taken);
  return { args: without(args, [root.data]), scope: { ...scope, beside: { theme, looks }, ...(scope.isOwn ? {} : { looks: rules.colors.outside(theme, looks) }) }, unknown };
}

/** The theme of one kind of widget in a widget that sets it: in its data, or as its own
 * arguments. One that `merges` keeps what the theme around it says. */
function partTheme(rules, part, args, scope, merges) {
  const { inside, gives } = rules.parts[part];
  const names = inside ? [inside] : gives;
  const isData = isNode(given(args, "data"));
  const said = isData ? args.data.arguments : Object.fromEntries(names.filter((name) => Object.hasOwn(args, name)).map((name) => [name, args[name]]));
  const { hold, restore } = handles();
  const theme = merges ? restore(resolve("part", { merge: true, said: hold(said), outer: hold(partOf(scope, part)) })) : said;
  return { args: without(args, isData ? ["data"] : names), scope: { ...scope, parts: { ...scope.parts, [part]: theme } }, unknown: unread("data", factsOf(rules.parts[part], theme), [], gives) };
}

const MERGE = /\.merge$/;
/** The themes inside a widget that is a theme itself, and its own arguments without them. */
function entered(rules, nameOf, args, scope) {
  const root = own(rules.roots, nameOf(rules.roots));
  if (root) return appTheme(rules, root, args, scope);
  const name = nameOf(rules.byPart);
  const part = own(rules.byPart, name.replace(MERGE, ""));
  return part ? partTheme(rules, part, args, scope, MERGE.test(name)) : { args, scope };
}
/** What a theme of one kind of widget says, which some keep in a style of their own. */
const factsOf = ({ inside }, theme) => (inside && theme ? (isNode(theme[inside]) ? (theme[inside].arguments ?? {}) : {}) : theme);

/** The theme of one kind of widget at a place: the widget that gives it, or the app's theme. */
const partOf = (scope, part) => scope.parts[part] ?? given(scope.theme, part)?.arguments;

function withThemes(rules, rule, args, scope) {
  const { hold, restore } = handles();
  const parts = listed(rule.part).map((name) => {
    const part = rules.parts[name];
    const near = hold(factsOf(part, partOf(scope, name)));
    const far = hold(factsOf(part, given(scope.theme, name)?.arguments));
    return { gives: part.gives, near, far };
  });
  const holder = rule.holds && given(args, rule.holds);
  const plan = resolve("take", {
    rule, args: hold(args), parts, theme: hold(scope.theme), beside: hold(scope.beside?.theme), holder: isNode(holder) ? hold(holder.arguments) : undefined,
  });
  if (!plan) return args;
  return isNode(holder) ? { ...args, [rule.holds]: { ...holder, arguments: restore(plan) } } : restore(plan);
}

const mapValue = (value, change) => (Array.isArray(value) ? value.map((item) => mapValue(item, change)) : isNode(value) || value?.control ? change(value) : value);

const lookOf = (looks) => {
  const schemes = new Set(looks.map(({ scheme }) => scheme));
  return { colors: colorPairs(looks), scheme: schemes.size === 1 ? [...schemes][0] : undefined };
};

/** The member of a theme that says what its icons look like (icon-theme.mjs). */
const ICONS = "iconTheme";

/** The colors at a place, the scheme when the themes there have only one, and what the theme says
 * about icons. */
function looksAt({ looks = [], beside, theme }, name) {
  if (!looks.length && !beside) return {};
  const icons = given(theme, ICONS);
  return { theme: { ...lookOf(looks), ...(icons ? { icons } : {}), ...(beside ? { beside: { look: name, ...lookOf(beside.looks) } } : {}) } };
}

/** A widget tree in which every widget has the arguments that its themes decide, and as `theme`
 * the colors that they set: `colors` reads those of a theme (theme-colors.mjs). `compose` gives
 * the arguments of a widget with the control it builds into itself, which has themes too, and
 * `nameOf` the name of a class in some rules. */
export function themed(root, { roots = {}, parts = {}, types = {}, everywhere = [], ...more } = {}, { compose, nameOf, colors } = {}) {
  const rules = { roots, parts, types, everywhere, colors, ...more };
  const defaults = rules.defaults ?? {};
  rules.known = [...Object.keys(parts), ...everywhere, ...Object.keys(defaults), ...Object.values(defaults).map(({ by }) => by)];
  rules.taken = Object.values(types).flatMap(({ beside = {} }) => Object.values(beside));
  const byPart = Object.fromEntries(Object.entries(parts).map(([part, { by }]) => [by, part]));
  const visit = (given, outer) => {
    const node = adapted(rules.adaptive, given, outer.theme);
    const type = node.type ?? "";
    const composed = compose?.(node) ?? node.arguments ?? {};
    const { args, scope, unknown = [] } = entered({ ...rules, byPart }, (names) => nameOf?.(type, names) ?? type, composed, outer);
    const rule = own(types, nameOf?.(type, types) ?? type);
    const all = rule ? withThemes(rules, rule, args, scope) : args;
    const inner = (value) => visit(value, scope);
    const inside = { ...node, ...looksAt(scope, colors?.look) };
    if (node.arguments || Object.keys(all).length) inside.arguments = Object.fromEntries(Object.entries(all).map(([name, value]) => [name, mapValue(value, inner)]));
    for (const key of ["children", "content"]) if (node[key]) inside[key] = mapValue(node[key], inner);
    if (unknown.length) inside.unread = [...(node.unread ?? []), ...unknown];
    return inside;
  };
  return visit(root, { theme: undefined, parts: {} });
}
