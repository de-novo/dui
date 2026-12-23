// A grid of cells that one view draws, such as NSMatrix: every cell has the same size, and the
// view knows which of them is chosen.
import { isDeepStrictEqual } from "node:util";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** Whether the view says that the cell at `index` is chosen: the cell itself, or its place. */
function isChosen(cell, index, { selectedCell, selectedCells = [], selectedRow, selectedColumn }, columns) {
  if ([selectedCell, ...selectedCells].some((one) => isNode(one) && isDeepStrictEqual(one, cell))) return true;
  return selectedRow === Math.floor(index / columns) && selectedColumn === index % columns;
}

/** The cells row by row. A chosen cell is on, and in a matrix that is a list it is highlighted
 * as well. `apart` is the platform's own space between two cells. */
export function grid(found, list, { rule, given }) {
  const { numberOfColumns: columns = 1, cellSize: [width, height] = [], intercellSpacing: [across, down] = rule.apart } = given;
  if (!Array.isArray(list) || !list.every(isNode) || !(columns > 0)) return false;
  const mark = rule.on[lastName(given.mode)] ?? rule.on.default;
  const sized = width === undefined ? [] : [["width", width], ["height", height]];
  const placed = list.map((cell, index) => ({
    type: "cell",
    declares: [...sized, ["display", "flex"], ["alignItems", "center"]],
    children: [isChosen(cell, index, given, columns) ? { ...cell, arguments: { ...cell.arguments, ...mark } } : cell],
  }));
  const rows = Array.from({ length: Math.ceil(placed.length / columns) }, (_, row) => placed.slice(row * columns, (row + 1) * columns));
  found.style.push(["display", "flex"], ["direction", "column"], ["gap", down]);
  found.children.push(...rows.map((row) => ({ type: "row", declares: [["display", "flex"], ["direction", "row"], ["gap", across]], children: row })));
}
