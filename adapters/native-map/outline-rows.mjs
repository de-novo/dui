// Rows of a list that hold other rows. `$rows` in rules/input/content.v1.json names the classes
// that are such a row (`outline`): the arguments with its title, the one that says that it is open
// and the one with the rows it holds. The rows in it follow it, each with how deep it lies.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** What a row that holds others shows, or `undefined` for any other widget. */
export function outlineOf(one, { outline }) {
  if (!outline?.classes.includes(one?.type)) return;
  const label = outline.label.map((name) => own(one.arguments, name)).find((value) => value !== undefined);
  const open = own(one.arguments, outline.open) === true;
  const inner = [own(one.arguments, outline.holds) ?? one.children ?? one.content ?? []].flat();
  return { label, open, inner: open ? inner : [] };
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
