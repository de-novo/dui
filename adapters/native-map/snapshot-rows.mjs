// The rows of an outline: an item that is not expanded hides the items in it. The producer runs
// the application's code that makes a cell and gives it with its item.
const isRow = (value) => !!value && typeof value === "object" && value.cell !== undefined;

/** The cells that show, from top to bottom. `undefined` for an entry that is no item with a cell. */
export function outlineRows(items, expanded) {
  if (!Array.isArray(items) || !items.every(isRow)) return;
  const rows = [];
  for (const { item, cell, items: inside = [] } of items) {
    const below = outlineRows(inside, expanded);
    if (!below) return;
    rows.push(cell, ...(expanded.includes(item) ? below : []));
  }
  return rows;
}

/** `outline`: the items of a section snapshot, or of one for each section. */
export function outline(found, value, { rule }) {
  const sections = [value].flat().map((one) => outlineRows(one?.arguments?.[rule.outline], one?.arguments?.[rule.expanded] ?? []));
  if (sections.includes(undefined)) return false;
  found.children.push(...sections.flat());
}
