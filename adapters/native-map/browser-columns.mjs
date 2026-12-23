// The columns of a browser: the rows of each step of a path. A delegate that gives items makes
// a list of cells for each column; one of the older kind fills a matrix, which looks different.
import { isDeepStrictEqual } from "node:util";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isMatrix = (column) => isNode(column) && column.type.endsWith("NSMatrix");

function cellsOf(column) {
  if (!isMatrix(column)) return Array.isArray(column) && column.every(isNode) ? column : undefined;
  const { cells, selectedCell } = column.arguments ?? {};
  if (!Array.isArray(cells) || !cells.every(isNode)) return;
  return cells.map((cell) => (isDeepStrictEqual(cell, selectedCell) ? { ...cell, arguments: { ...cell.arguments, isSelected: true } } : cell));
}

/** The columns that are loaded, and the empty ones that the browser keeps room for. The keys
 * go to the column of the last chosen row while the browser has them. */
export function browse(found, columns, { rule, given }) {
  if (!Array.isArray(columns)) return false;
  const rows = columns.map(cellsOf);
  if (rows.includes(undefined)) return false;
  const active = given[rule.focused] === true ? rows.findLastIndex((cells) => cells.some((cell) => cell.arguments?.isSelected)) : -1;
  const loaded = rows.map((content, index) => ({ control: { kind: "browser-column", ...(index === active ? { state: ["focused"] } : {}) }, content }));
  const empty = Math.max((given[rule.room] ?? 0) - rows.length, 0);
  const rest = Array.from({ length: empty }, () => ({ control: { kind: "browser-column", numbers: { empty: 1 } }, content: [] }));
  if (columns.some(isMatrix)) found.variant = "cells";
  (found.slots.content ??= []).push(...loaded, ...rest);
}
