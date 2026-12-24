// The columns of an `NSTableView` whose size changed, by its `columnAutoresizingStyle`. Measured on
// macOS 26.5 with three columns in tables from 200 to 500 points: what the columns leave of the new
// width goes to all of them alike, to the first or the last alone, or to one after the other until
// each is at its limit. The styles of the table keep room at the sides of the columns.
import { Missing } from "./missing-fact.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const half = (value) => Math.round(value * 2) / 2;
const clamped = (value, { min, max }) => Math.min(Math.max(value, min), max);

/** The room beside the columns, and whether the last one has room after it too. */
const SIDES = { automatic: 32, inset: 32, sourceList: 32, fullWidth: 12, plain: 0 };
const SPACING = 17;

/** Gives `change` points to the columns in this order, each up to its limit. */
function inTurn(columns, change) {
  let left = change;
  return columns.map((column) => {
    const width = clamped(column.width + left, column);
    left -= width - column.width;
    return width;
  });
}

/** Gives the same share to every column. What one cannot take goes to the others, and the last one
 * takes no more than the rounding to half points has left. */
function alike(columns, change) {
  const widths = columns.map(({ width }) => width);
  let left = change;
  const give = (index, wanted) => {
    left -= wanted - widths[index];
    widths[index] = wanted;
  };
  let open = widths.map((_, index) => index);
  for (;;) {
    const share = left / open.length;
    const limited = open.filter((index) => clamped(widths[index] + share, columns[index]) !== widths[index] + share);
    if (!limited.length) {
      const step = half(share);
      for (const index of open) give(index, half(widths[index] + (Math.abs(step) < Math.abs(left) ? step : left)));
      return widths;
    }
    for (const index of limited) give(index, clamped(widths[index] + share, columns[index]));
    open = open.filter((index) => !limited.includes(index));
  }
}

const reversed = (columns, change) => inTurn(columns.toReversed(), change).toReversed();
const STYLES = {
  noColumnAutoresizing: (columns) => columns.map(({ width }) => width),
  uniformColumnAutoresizingStyle: alike,
  sequentialColumnAutoresizingStyle: reversed,
  reverseSequentialColumnAutoresizingStyle: inTurn,
  lastColumnOnlyAutoresizingStyle: (columns, change) => [...columns.slice(0, -1).map(({ width }) => width), ...inTurn(columns.slice(-1), change)],
  firstColumnOnlyAutoresizingStyle: (columns, change) => [...inTurn(columns.slice(0, 1), change), ...columns.slice(1).map(({ width }) => width)],
};

/** The widths of the columns in a table that has the width of its `frame`. The rule names its arguments. */
export function resizedWidths(columns, given, rule) {
  const frame = own(given, rule.frame);
  if (frame === undefined || !columns.length) return columns.map(({ width }) => width);
  const table = Array.isArray(frame) ? frame.at(-2) : frame?.width;
  const style = own(STYLES, lastName(own(given, rule.by) ?? "lastColumnOnlyAutoresizingStyle"));
  const sides = own(SIDES, lastName(own(given, rule.style) ?? "automatic"));
  if (!Number.isFinite(table) || !style || sides === undefined) throw new Missing("The width of the table, or how its columns take it, is not known");
  const spacing = own(given, rule.spacing)?.width ?? own(given, rule.spacing)?.[0] ?? SPACING;
  const gaps = lastName(own(given, rule.style)) === "plain" ? columns.length : columns.length - 1;
  const limits = columns.map(({ column, width }) => ({ width, min: own(column.arguments, "minWidth") ?? 10, max: own(column.arguments, "maxWidth") ?? Infinity }));
  return style(limits, table - sides - gaps * spacing - limits.reduce((sum, { width }) => sum + width, 0));
}
