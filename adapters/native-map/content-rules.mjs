// The rules of rules/input/content.v1.json: what each argument of a native widget means.
import { platforms } from "./content-tables.mjs";
import { constructed } from "./named-constructors.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The rules of a platform by name, a class or a kind of control, with those of the platform it
 * builds on. A name with `$also` changes only some of the rules that it has there. */
function layered(base, own) {
  const changed = Object.entries(own).map(([name, { $also, ...rules }]) => [name, $also ? { ...base[name], ...rules } : rules]);
  return { ...base, ...Object.fromEntries(changed) };
}

/** The classes of a platform. One with `$like` has the rules of another class beside its own. */
function classesOf(types) {
  const alike = ([name, { $like, ...rules }]) => [name, $like ? { ...types[$like], ...rules } : rules];
  return Object.fromEntries(Object.entries(types).map(alike));
}

/** The rules of a platform, with those of the platform it builds on. */
function tableOf(platform) {
  const written = own(platforms, platform);
  const table = written && { ...written, types: classesOf(written.types ?? {}) };
  if (!table?.extends) return table;
  const base = tableOf(table.extends);
  return {
    prefixes: [...(table.prefixes ?? []), ...(base.prefixes ?? [])],
    types: { ...layered(base.types, table.types), "*": { ...base.types["*"], ...table.types["*"] } },
    kinds: layered(base.kinds, table.kinds ?? {}),
    calls: { ...base.calls, ...table.calls },
    modifiers: { ...base.modifiers, ...table.modifiers },
    entries: { ...base.entries, ...table.entries },
    composes: { ...base.composes, ...table.composes },
    environment: layered(base.environment ?? {}, table.environment ?? {}),
    themes: table.themes ?? base.themes,
    words: table.words ?? base.words,
    tooltips: table.tooltips ?? base.tooltips,
    icons: table.icons ?? base.icons,
    replacedBy: table.replacedBy ?? base.replacedBy,
    inlineContent: table.inlineContent ?? base.inlineContent,
    lazyItems: table.lazyItems ?? base.lazyItems,
    modelLists: table.modelLists ?? base.modelLists,
    routeBars: table.routeBars ?? base.routeBars,
    windows: table.windows ?? base.windows,
    callsOf: table.callsOf ?? base.callsOf,
    overflow: table.overflow ?? base.overflow,
    movedBars: table.movedBars ?? base.movedBars,
    drawers: table.drawers ?? base.drawers,
    carousels: table.carousels ?? base.carousels,
    contentColors: table.contentColors ?? base.contentColors,
    animations: table.animations ?? base.animations,
    tabPages: table.tabPages ?? base.tabPages,
    fieldCounter: table.fieldCounter ?? base.fieldCounter,
  };
}
const tables = new Map();
function table(platform) {
  if (!tables.has(platform)) tables.set(platform, tableOf(platform));
  return tables.get(platform);
}

/** What the calls and the modifiers of a platform mean (widget-changes.mjs). */
export const changeRules = (platform) => table(platform) ?? {};

/** What the platform's own names of one kind show, such as those of the system tab items. */
export const namedEntries = (platform, kind) => own(table(platform)?.entries, kind);

/** What the themes of a platform decide for the widgets in them (theme-arguments.mjs). */
export const themeRules = (platform) => table(platform)?.themes;

/** The control that a class builds into itself (composed-widgets.mjs). */
export const composedRule = (platform, type) => own(table(platform)?.composes, nameIn(platform, type, table(platform)?.composes));

/** The names a class can have in a table: its own, and those with and without a known package.
 * What a named constructor makes has the names of its class after them. */
function namesOf(platform, type) {
  const made = constructed(platform, type);
  const { prefixes = [] } = table(platform) ?? {};
  const bare = prefixes.filter((prefix) => type?.startsWith(prefix)).map((prefix) => type.slice(prefix.length));
  return [type, ...bare, ...[type, ...bare].flatMap((short) => prefixes.map((prefix) => prefix + short)), ...(made ? namesOf(platform, made.type) : [])];
}

/** What a class is called in `rules`, or its own name. */
export const nameIn = (platform, type, rules) => namesOf(platform, type).find((name) => own(rules, name)) ?? type;

/** The rules of one class, by its full name or its name in a known package, and those of
 * every class that is the same `kind` of control. */
export function contentRules(platform, type, kind) {
  const { types = {}, kinds = {} } = table(platform) ?? {};
  const name = namesOf(platform, type).find((candidate) => own(types, candidate) && candidate !== "*");
  return { exact: own(types, name), any: { ...types["*"], ...own(kinds, kind) } };
}

/** The rule of one argument: `exact` when the class itself has it. */
export function contentRule(platform, type, argument, kind) {
  const { exact, any } = contentRules(platform, type, kind);
  const rule = own(exact, argument);
  return rule !== undefined ? { rule, exact: true } : { rule: own(any, argument), exact: false };
}
