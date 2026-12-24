// The rows that a list model of GTK gives, in their order. Models wrap each other: one takes a
// slice of another, one joins several, one says which row is selected. What a filter, a sorter
// or a function of the app decides is the app's own code, so its `result` has to be given.
// `models` of `modelLists` in rules/input/content names what each class does.
import { returned } from "./callback-results.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isCount = (value) => Number.isInteger(value) && value >= 0;

/** Why the rows of a model are not known. */
class Unknown extends Error {}
const unless = (value, reason) => {
  if (value === undefined) throw new Unknown(reason);
  return value;
};
const noResult = (type, name) => `What the code in ${name} of ${type} returns is not known`;

const does = {
  /** The model's own rows, as the app fills it. */
  rows: ({ type, given, rule }) => {
    const values = unless(Array.isArray(given[rule.from]) ? given[rule.from] : undefined, `The rows of ${type} are not known`);
    return values.map((value) => ({ value: rule.as ? { type: rule.as.type, arguments: { [rule.as.argument]: value } } : value }));
  },

  /** The same rows as the model it wraps. */
  same: ({ inner }) => inner(),

  /** Some rows in the middle. */
  slice: ({ inner, type, given, rule }) => {
    const [offset, size] = [given.offset ?? 0, given.size ?? rule.size];
    if (![offset, size].every(isCount)) throw new Unknown(`The slice of ${type} is not two numbers`);
    return inner().slice(offset, offset + size);
  },

  /** The rows of several models, one after the other. */
  joined: ({ inner, rows }) => inner().flatMap(({ value }) => rows(value)),

  /** The rows for which the filter holds. */
  filtered: ({ inner, type, given }) => {
    if (given.filter === undefined || given.filter === null) return inner();
    const kept = unless(returned(given.filter), noResult(type, "filter"));
    return inner().filter((_, at) => kept[at] === true);
  },

  /** The rows in another order: `result` names the place of each in the model below. */
  sorted: ({ inner, type, given }) => {
    if (given.sorter === undefined || given.sorter === null) return inner();
    const all = inner();
    const order = byNumber(given.sorter) ?? unless(returned(given.sorter), noResult(type, "sorter"));
    if (order.length !== all.length || order.some((at) => !all[at])) throw new Unknown(`The order of ${type} does not name every row once`);
    const starts = returned(given["section-sorter"]);
    if (given["section-sorter"] && !starts) throw new Unknown(noResult(type, "section-sorter"));
    return order.map((at, place) => ({ ...all[at], ...(starts?.includes(place) && { starts: true }) }));
  },

  /** What a function of the app makes of each row. */
  mapped: ({ inner, type, given }) => {
    const made = unless(returned(given["map-func"]), noResult(type, "map-func"));
    return inner().map((row, at) => ({ ...row, value: made[at] }));
  },

  /** One row or none is selected, which a place outside the rows says. The first one is, unless
   * the app says another. */
  chosen: ({ inner, given }) => {
    const all = inner();
    const item = given["selected-item"];
    const same = item === undefined || item === null ? -1 : all.findIndex(({ value }) => JSON.stringify(value) === JSON.stringify(item));
    const at = given.selected ?? (same >= 0 ? same : given.autoselect === false ? -1 : 0);
    return all.map((row, place) => ({ ...row, selected: place === at }));
  },

  /** Any rows are selected. */
  marked: ({ inner, type, given }) => {
    const marks = given.selection === undefined ? [] : unless(returned(given.selection), noResult(type, "selection"));
    return inner().map((row, at) => ({ ...row, selected: marks.includes(at) }));
  },

  /** Only the rows that are selected in the model below. */
  selected: ({ inner }) => inner().filter(({ selected }) => selected).map(({ selected: _selected, ...row }) => row),

  /** Rows that code of the app, or the files on the disk, decide. */
  app: ({ type }) => {
    throw new Unknown(`The rows that ${type} gives are not known`);
  },
};

/** The order that a sorter of numbers makes, when what it compares is given and no two rows
 * are equal. */
function byNumber({ type, arguments: given = {} }) {
  if (type !== "GtkNumericSorter") return undefined;
  const values = returned(given.expression);
  if (!Array.isArray(values) || !values.every(Number.isFinite) || new Set(values).size !== values.length) return undefined;
  const sign = String(given["sort-order"] ?? "ascending").toLowerCase().endsWith("descending") ? -1 : 1;
  return values.map((_, at) => at).sort((a, b) => sign * (values[a] - values[b]));
}

function rowsIn(rules, model) {
  if (Array.isArray(model)) return model.map((value) => ({ value }));
  if (typeof model !== "object" || !model) throw new Unknown("The model of the list is not known");
  const { type, arguments: given = {} } = model;
  // The rows that the app or its caller found, whatever the model does.
  const said = returned(model);
  if (Array.isArray(said)) return said.map((one) => (one && typeof one === "object" && Object.hasOwn(one, "value") ? one : { value: one }));
  const rule = unless(own(rules, type), `The rows of ${type} are not known`);
  const rows = (inside) => rowsIn(rules, inside);
  const inner = () => rows(given.model);
  return does[rule.does]({ type, given, rule, rows, inner });
}

/** The rows of a model, each with its `value` and what else is known of it, or why not. */
export function modelRows(rules, model) {
  try {
    return { rows: rowsIn(rules, model) };
  } catch (error) {
    if (!(error instanceof Unknown)) throw error;
    return { unknown: error.message };
  }
}
