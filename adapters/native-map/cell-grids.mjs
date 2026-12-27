// A grid of cells that one view draws, such as NSMatrix: every cell has the same size, and the
// view knows which of them is chosen.
import { appearance } from "./appearance.mjs";
import { isDeepStrictEqual } from "node:util";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

export function grid(found, list, { rule, given }) {
  const { numberOfColumns: columns = 1, cellSize: [width, height] = [], intercellSpacing: [across, down] = rule.apart } = given;
  if (!Array.isArray(list) || !list.every(isNode) || !(columns > 0)) return false;
  const { selectedCell, selectedCells = [], mode, selectedRow: row, selectedColumn: column } = given;
  const { when, color } = rule.backdrop ?? {};
  const cells = list.map((cell) => ({
    equal: [selectedCell, ...selectedCells].some((one) => isNode(one) && isDeepStrictEqual(one, cell)),
    highlighted: !!cell.arguments?.isHighlighted,
  }));
  const out = appearance("grid", { rule, cells, columns: +columns, row, column, width, height, across, down, mode,
    fill: given[rule.fills], draw: given[when], color: given[color] });
  const placed = out.cells.map(({ mark, declares }, i) => {
    const cell = list[i];
    const shown = mark === undefined ? cell : { ...cell, arguments: { ...cell.arguments, ...mark } };
    if (height === undefined && declares[1]?.[0] === "height") declares[1][1] = undefined;
    return { type: "cell", declares, children: [shown] };
  });
  out.style.at(-1)[1] = down;
  out.row.at(-1)[1] = across;
  found.style.push(...out.style);
  found.children.push(...Array.from({ length: out.count }, (_, i) => ({
    type: "row", declares: [...out.row], children: placed.slice(i * columns, (i + 1) * columns),
  })));
}
