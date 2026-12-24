// The colors that a look draws a kind of control with: the `$tokens` in its description, in the
// text styles and the controls inside it, and in the values of those tokens. Only these can
// change when an app sets colors of its own.
import { readFileSync } from "node:fs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const TOKEN = /\$([a-z][A-Za-z0-9]*)/g;

const tables = new Map();
/** The tables of a look: its own, and that of the look it extends. */
function tablesOf(look) {
  if (!tables.has(look)) {
    const table = JSON.parse(readFileSync(new URL(`../../rules/controls/${look}.v1.json`, import.meta.url), "utf8"));
    tables.set(look, table.extends ? [table, ...tablesOf(table.extends)] : [table]);
  }
  return tables.get(look);
}

/** A color of a look in a scheme, or `undefined` when it has none of that name. */
export function colorIn(look, name, scheme) {
  const entry = tablesOf(look).map((table) => own(table.colors, name)).find(Boolean);
  const value = entry && ((scheme === "dark" ? entry.dark : undefined) ?? entry.light);
  return value?.startsWith("$") ? colorIn(look, value.slice(1), scheme) : value;
}

/** Every text style and every control that a description names. */
function* namedIn(value) {
  if (Array.isArray(value)) for (const inner of value) yield* namedIn(inner);
  else if (value && typeof value === "object") {
    if (typeof value.type === "string") yield ["text", value.type];
    if (value.use) yield ["controls", value.use.kind];
    for (const inner of Object.values(value)) yield* namedIn(inner);
  }
}

const VARIANT = /^(!?)variant:(.*)$/;
/** Whether an entry of a description can stand for a control of this variant, in any state. */
const suits = (conditions, variant) =>
  conditions.every((one) => {
    const [, not, names] = VARIANT.exec(one) ?? [];
    return names === undefined || names.split("|").includes(variant) !== Boolean(not);
  });

/** A description without the entries for other variants. */
const forVariant = (look, variant) => JSON.parse(JSON.stringify(look, (_, value) => (Array.isArray(value) ? value.filter((one) => suits([...(one?.if ?? []), ...(one?.only ?? [])], variant)) : value)));

const found = new Map();
/** The names of the colors that a look uses for a kind of control; of one variant when it is
 * given, as a string or as null for none. */
export function colorsOf(look, kind, variant) {
  const key = `${look}/${kind}/${variant}`;
  if (found.has(key)) return found.get(key);
  const layers = tablesOf(look);
  const seen = new Set();
  const colors = new Set();
  const read = (field, name) => {
    const entry = layers.map((table) => own(table[field], name)).find(Boolean);
    if (!entry || seen.has(`${field}/${name}`)) return;
    seen.add(`${field}/${name}`);
    if (field === "colors") colors.add(name);
    follow(variant !== undefined && field === "controls" && name === kind ? forVariant(entry, variant) : entry);
  };
  const follow = (entry) => {
    for (const [, name] of JSON.stringify(entry).matchAll(TOKEN)) read("colors", name);
    for (const [field, name] of namedIn(entry)) read(field, name);
  };
  read("controls", kind);
  // The style that every control of the look starts with.
  if (seen.size) for (const table of layers) if (table.base) follow(table.base);
  found.set(key, colors);
  return colors;
}
