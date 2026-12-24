// The cells of a GTK tree that a user can edit. While one is edited, a field stands in its place.
//
// https://docs.gtk.org/gtk4/class.CellRendererSpin.html
export const gtkCellActions = {
  /** The text of a cell with a number: as it is, or in the field with as many `digits` as the cell has. */
  numberCell(found, value, { rule: { numberCell: rule }, given }) {
    const number = Number.parseFloat(value);
    if (given.editing === true && !Number.isFinite(number)) return false;
    const text = given.editing === true ? number.toFixed(given[rule.digits] ?? 0) : String(value);
    (found.slots.text ??= []).push(text);
    if (given.editing !== true) return;
    // The editor takes the focus when it opens.
    found.numbers.cell = 1;
    found.states.push("focused");
  },
};
