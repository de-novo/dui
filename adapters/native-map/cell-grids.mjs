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

/** The color behind each cell, when the view draws one. */
function colorBehind({ when, color } = {}, given) {
  return given[when] === true && typeof given[color] === "string" ? [["background", { kind: "color", value: given[color].toLowerCase() }]] : [];
}

/** The cells row by row. A chosen cell is on, and in a matrix that is a list it is highlighted
 * as well. `apart` is the platform's own space between two cells. Cells that `fills` names share
 * the room of the view, and all but a highlighted one have the color behind them. */
export function grid(found, list, { rule, given }) {
  const { numberOfColumns: columns = 1, cellSize: [width, height] = [], intercellSpacing: [across, down] = rule.apart } = given;
  if (!Array.isArray(list) || !list.every(isNode) || !(columns > 0)) return false;
  const isFilled = given[rule.fills] === true;
  const mark = rule.on[lastName(given.mode)] ?? rule.on.default;
  const share = [["grow", 1], ["flexBasis", 0]];
  const sized = width === undefined ? [] : [["width", width], ["height", height]];
  const placed = list.map((cell, index) => {
    const shown = isChosen(cell, index, given, columns) ? { ...cell, arguments: { ...cell.arguments, ...mark } } : cell;
    const backdrop = shown.arguments?.isHighlighted ? [] : colorBehind(rule.backdrop, given);
    return { type: "cell", declares: [...(isFilled ? share : sized), ...backdrop, ["display", "flex"], ["alignItems", "center"]], children: [shown] };
  });
  const rows = Array.from({ length: Math.ceil(placed.length / columns) }, (_, row) => placed.slice(row * columns, (row + 1) * columns));
  found.style.push(["display", "flex"], ["direction", "column"], ["gap", down]);
  found.children.push(...rows.map((row) => ({ type: "row", declares: [...(isFilled ? share : []), ["display", "flex"], ["direction", "row"], ["gap", across]], children: row })));
}
