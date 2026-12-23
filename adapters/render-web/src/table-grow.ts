/**
 * `tableLayout: grow`, which CSS has no word for: every column as wide as its content asks
 * for, and what is left of the table's width shared by the `grow` of its columns, the
 * largest `grow` of a cell that sits in one column.
 *
 * The renderer lays such a table out automatically and marks it with `data-dui-table-grow`.
 * This pass reads each column's max-content width from the table laid out at its max-content
 * width, then gives the columns their widths with a fixed layout and a column group of its
 * own. A table without room left keeps its automatic widths, as dui-layout does. A table with
 * room left and no growing column, collapsed borders, columns of its own, or a column without
 * a cell of its own keeps its automatic widths and is reported with `tableLayout` in
 * `data-dui-unresolved`.
 *
 * It runs after every style pass and replaces the column group it added before.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function growTableColumns(root: ParentNode): void {
  const px = (text: string): number => {
    const amount = Number.parseFloat(text);
    return Number.isFinite(amount) ? amount : 0;
  };
  const report = (table: HTMLElement) => {
    const parts = (table.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("tableLayout")) parts.push("tableLayout");
    table.dataset.duiUnresolved = parts.join(" ");
  };
  // The cells that sit in one column, by column, with rows spanned from above skipped.
  const singleCells = (table: HTMLTableElement): [HTMLTableCellElement[][], number] => {
    const columns: HTMLTableCellElement[][] = [];
    const taken: number[] = [];
    let count = 0;
    for (const row of table.rows) {
      let column = 0;
      for (const cell of row.cells) {
        while ((taken[column] ?? 0) > 0) column += 1;
        if (cell.colSpan === 1) (columns[column] ??= []).push(cell);
        for (let at = column; at < column + cell.colSpan; at += 1) taken[at] = cell.rowSpan;
        column += cell.colSpan;
      }
      count = Math.max(count, column, taken.length);
      for (let at = 0; at < taken.length; at += 1) taken[at] = Math.max(0, (taken[at] ?? 0) - 1);
    }
    return [columns, count];
  };
  const grow = (table: HTMLTableElement): void => {
    table.querySelector(":scope > colgroup[data-dui-grow-columns]")?.remove();
    if (table.querySelector(":scope > colgroup, :scope > col")) return report(table);
    const [cells, count] = singleCells(table);
    if (!count || cells.length < count || cells.some((column) => !column?.length))
      return report(table);
    const inline = table.style.width;
    table.style.width = "max-content";
    const wanted = cells.map((column) =>
      Math.max(...column.map((cell) => cell.getBoundingClientRect().width)),
    );
    table.style.width = inline;
    const shares = cells.map((column) =>
      Math.max(...column.map((cell) => px(getComputedStyle(cell).flexGrow))),
    );
    const computed = getComputedStyle(table);
    if (computed.borderCollapse === "collapse") return report(table);
    const spacing = px(computed.borderSpacing);
    const edges = ["borderLeftWidth", "borderRightWidth", "paddingLeft", "paddingRight"] as const;
    const available =
      table.getBoundingClientRect().width -
      edges.reduce((sum, edge) => sum + px(computed[edge]), 0) -
      spacing * (count + 1);
    const total = wanted.reduce((sum, width) => sum + width, 0);
    const shared = shares.reduce((sum, share) => sum + share, 0);
    if (available <= total) return;
    if (shared <= 0) return report(table);
    const share = (available - total) / shared;
    const group = document.createElement("colgroup");
    group.dataset.duiGrowColumns = "";
    for (const [index, width] of wanted.entries()) {
      const column = document.createElement("col");
      column.style.width = `${width + share * shares[index]}px`;
      group.append(column);
    }
    table.prepend(group);
    table.style.tableLayout = "fixed";
  };
  for (const table of root.querySelectorAll<HTMLTableElement>("table[data-dui-table-grow]"))
    grow(table);
}
