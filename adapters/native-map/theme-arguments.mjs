// Arguments that a widget leaves to the theme it stands in: `themes` of
// rules/input/content.v1.json. The nearest theme of the app and the nearest theme of the kind
// of widget decide, and what the widget says itself is stronger than both.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const given = (object, key) => own(object, key) ?? undefined;
const listed = (value) => (value === undefined ? [] : [value].flat());

/** The arguments with those of `more` that they do not state. `null` is not a statement. */
const filled = (some, more) => ({ ...more, ...Object.fromEntries(Object.entries(some ?? {}).filter(([, value]) => value !== null && value !== undefined)) });

/** What the platform the app runs on decides, when the theme names that platform. */
function withDefaults(theme, defaults = {}) {
  const found = { ...theme };
  for (const [name, { by, of, same }] of Object.entries(defaults)) {
    const usual = own(of, lastName(given(theme, by)));
    if (usual !== undefined && (given(theme, name) === undefined || lastName(theme[name]) === same)) found[name] = usual;
  }
  return found;
}

/** The theme data in an argument, or a copy of the theme around it with some changes. */
const dataOf = (value, outer) => (value.type.endsWith(".copyWith") ? filled(value.arguments, outer) : (value.arguments ?? {}));

/** Which argument of an app is its theme: the dark one only when the app asks for it. */
function themeArgument({ data, dark, mode }, args) {
  const isDark = mode !== undefined && lastName(given(args, mode)) === "dark" && isNode(given(args, dark));
  return isDark ? dark : data;
}

const without = (args, names) => Object.fromEntries(Object.entries(args).filter(([name]) => !names.includes(name)));

/** The app's theme in a widget that sets one, and the other arguments of that widget. */
function appTheme(rules, root, args, scope) {
  const name = themeArgument(root, args);
  if (!isNode(given(args, name))) return { args, scope };
  const theme = withDefaults(dataOf(args[name], scope.theme), rules.defaults);
  const unknown = Object.keys(theme).filter((one) => !isKnown(rules, one, theme[one]));
  // Without a mode the scheme of the system decides between the two.
  const isDecided = ["light", "dark"].includes(lastName(given(args, root.mode)));
  return { args: without(args, isDecided ? [root.data, root.dark, root.mode] : [name]), scope: { ...scope, theme }, unknown: unknown.map((one) => `${name}.${one}`) };
}

/** The theme of one kind of widget in a widget that sets it: in its data, or as its own
 * arguments. One that `merges` keeps what the theme around it says. */
function partTheme(rules, part, args, scope, merges) {
  const { inside, gives } = rules.parts[part];
  const names = inside ? [inside] : gives;
  const isData = isNode(given(args, "data"));
  const said = isData ? args.data.arguments : Object.fromEntries(names.filter((name) => Object.hasOwn(args, name)).map((name) => [name, args[name]]));
  const theme = merges ? filled(said, partOf(scope, part)) : said;
  return { args: without(args, isData ? ["data"] : names), scope: { ...scope, parts: { ...scope.parts, [part]: theme } }, unknown: unread(rules, part, theme).map((one) => `data.${one}`) };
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
const isKnown = ({ parts, everywhere, usual = {}, defaults = {} }, name, value) =>
  Object.hasOwn(parts, name) || everywhere.includes(name) || own(usual, name) === value || Object.values(defaults).some(({ by }) => by === name);
const unread = ({ parts }, part, theme) => Object.keys(factsOf(parts[part], theme)).filter((name) => !parts[part].gives.includes(name));

/** What a theme of one kind of widget says, which some keep in a style of their own. */
const factsOf = ({ inside }, theme) => (inside && theme ? (isNode(theme[inside]) ? (theme[inside].arguments ?? {}) : {}) : theme);

/** The theme of one kind of widget at a place: the widget that gives it, or the app's theme. */
const partOf = (scope, part) => scope.parts[part] ?? given(scope.theme, part)?.arguments;

/** What the themes around a widget say about its arguments. */
function saidAbove(rules, { part, takes, behind = [], app = [] }, scope) {
  const found = {};
  const take = (names, from) => {
    for (const name of names) if (found[name] === undefined && given(from, name) !== undefined) found[name] = from[name];
  };
  for (const one of listed(part)) {
    const [near, far] = [partOf(scope, one), given(scope.theme, one)?.arguments].map((theme) => factsOf(rules.parts[one], theme));
    take(takes ?? rules.parts[one].gives, near);
    take(behind, far);
  }
  take(app, scope.theme);
  return found;
}

/** The arguments of a widget with what its themes say, where the widget keeps such facts. */
function withThemes(rules, rule, args, scope) {
  const above = saidAbove(rules, rule, scope);
  if (!Object.keys(above).length) return args;
  const holder = rule.holds && given(args, rule.holds);
  if (isNode(holder)) return { ...args, [rule.holds]: { ...holder, arguments: filled(holder.arguments, without(above, Object.keys(filled(args)))) } };
  return filled(args, above);
}

const mapValue = (value, change) => (Array.isArray(value) ? value.map((item) => mapValue(item, change)) : isNode(value) || value?.control ? change(value) : value);

/** A widget tree in which every widget has the arguments that its themes decide. `compose` gives
 * the arguments of a widget with the control it builds into itself, which has themes too, and
 * `nameOf` the name of a class in some rules. */
export function themed(root, { roots = {}, parts = {}, types = {}, everywhere = [], ...more } = {}, { compose, nameOf } = {}) {
  const rules = { roots, parts, everywhere, ...more };
  const byPart = Object.fromEntries(Object.entries(parts).map(([part, { by }]) => [by, part]));
  const visit = (node, outer) => {
    const type = node.type ?? "";
    const composed = compose?.(node) ?? node.arguments ?? {};
    const { args, scope, unknown = [] } = entered({ ...rules, byPart }, (names) => nameOf?.(type, names) ?? type, composed, outer);
    const rule = own(types, nameOf?.(type, types) ?? type);
    const all = rule ? withThemes(rules, rule, args, scope) : args;
    const inner = (value) => visit(value, scope);
    const inside = { ...node };
    if (node.arguments || Object.keys(all).length) inside.arguments = Object.fromEntries(Object.entries(all).map(([name, value]) => [name, mapValue(value, inner)]));
    for (const key of ["children", "content"]) if (node[key]) inside[key] = mapValue(node[key], inner);
    if (unknown.length) inside.unread = [...(node.unread ?? []), ...unknown];
    return inside;
  };
  return visit(root, { theme: undefined, parts: {} });
}
