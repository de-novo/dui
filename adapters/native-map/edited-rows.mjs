// What SwiftUI puts beside the rows of a list while the user edits it. `editing` of a `$rows` rule
// (rules/input/content.v1.json) names the arguments: the mode of the list, and what lets the user
// delete or move the rows of a loop. Measured on Mac Catalyst 26.5 with the cells of the
// collection view that SwiftUI makes: a row that can be neither deleted, moved nor marked stays.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const isGiven = (value) => value !== undefined && value !== null;
/** An accessory of a cell of UIKit, which SwiftUI makes for its rows. */
const accessory = (name, given = {}) => ({ type: `UIKit.UICellAccessory.${name}`, arguments: { displayed: "always", ...given } });

/** The arguments that only say what editing does, for the group and for one row. */
export const editingNames = ({ editing } = {}) => ({ group: editing ? [editing.deletes, editing.moves] : [], row: editing ? [editing.keeps, editing.stays] : [] });

/** What the user can do with the rows of a list. Rows are marked when several can be chosen. */
export function editsOf(given, { editing, chosen }) {
  if (!editing?.on.includes(lastName(own(given, editing.by)))) return;
  return { marks: Array.isArray(own(given, chosen)), deletes: false, moves: false };
}

/** The same inside a group that adds a way to edit its rows. */
export function editsIn(edits, given, { editing }) {
  if (!edits) return;
  const [deletes, moves] = [editing.deletes, editing.moves].map((name) => isGiven(own(given, name)));
  return { ...edits, deletes: edits.deletes || deletes, moves: edits.moves || moves };
}

/** The row with its controls: one that deletes it, a circle that marks it, and a handle. */
export function editedRow(row, edits, said, { editing } = {}, isChosen) {
  if (!edits) return row;
  const deletes = edits.deletes && own(said, editing.keeps) !== true;
  const moves = edits.moves && own(said, editing.stays) !== true;
  if (!deletes && !moves && !edits.marks) return row;
  const numbers = { ...(deletes ? { editing: 1, delete: 1 } : {}), ...(edits.marks ? { choosing: 1 } : {}) };
  const leading = edits.marks ? [accessory("multiselect", isChosen ? { isSelected: true } : {})] : [];
  const trailing = moves ? [accessory("reorder")] : [];
  if (!row.control) {
    const accessories = [row.arguments?.accessories ?? [], leading, trailing].flat();
    return { ...row, arguments: { ...row.arguments, ...(accessories.length ? { accessories } : {}) }, gives: { ...row.gives, numbers: { ...row.gives?.numbers, ...numbers } } };
  }
  const slots = Object.fromEntries(Object.entries({ "leading-accessory": leading, trailing }).filter(([, items]) => items.length));
  return { ...row, control: { ...row.control, ...(Object.keys(numbers).length ? { numbers: { ...row.control.numbers, ...numbers } } : {}) }, slots: { ...row.slots, ...slots } };
}
