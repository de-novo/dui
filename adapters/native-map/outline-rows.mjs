// Rows of a list that hold other rows. `$rows` in rules/input/content.v1.json names the classes
// that are such a row (`outline`): the arguments with its title, the one that says that it is open
// and the one with the rows it holds. The rows in it follow it, each with how deep it lies.
// A list or a group can also read from its data which entries hold others (`tree`).
import { pathOf, valueAt } from "./key-paths.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** What a row that holds others shows, or `undefined` for any other widget. */
export function outlineOf(one, { outline }) {
  if (!outline?.classes.includes(one?.type)) return;
  const label = outline.label.map((name) => own(one.arguments, name)).find((value) => value !== undefined);
  const open = own(one.arguments, outline.open) === true;
  const inner = [own(one.arguments, outline.holds) ?? one.children ?? one.content ?? []].flat();
  return { label, open, inner: open ? inner : [] };
}

/** The rows of a list whose data says which entries hold others: those are closed groups, as SwiftUI
 * makes them, under the row of the entry. Rows of a running list that are such groups already stay as they
 * are. `undefined` when nothing tells it for each row. */
export function branched(rows, given, { tree, outline }) {
  const path = pathOf(own(given, tree?.holds));
  if (path !== undefined && rows.some((row) => outline.classes.includes(row?.type))) return rows;
  const data = own(given, tree?.data);
  if (path === undefined || !Array.isArray(data) || data.length !== rows.length) return;
  const [type] = outline.classes;
  const [label] = outline.label;
  return rows.map((row, at) => (valueAt(data[at], path) == null ? row : { type, arguments: { [label]: row, [outline.open]: false } }));
}

/** A row with its place among those that hold others. */
export function placedRow(row, { depth, open }) {
  const facts = { ...(depth ? { depth } : {}), ...(open === undefined ? {} : { children: 1 }) };
  if (!Object.keys(facts).length) return row;
  const say = (said = {}) => {
    const states = open ? ["expanded"] : [];
    return { ...said, numbers: { ...said.numbers, ...facts }, states: [...(said.states ?? []), ...states] };
  };
  if (!row.control) return { ...row, gives: say(row.gives) };
  const { states, ...control } = say({ ...row.control, states: row.control.state });
  return { ...row, control: { ...control, ...(states.length ? { state: states } : {}) } };
}
