// The rows of a Flutter `PaginatedDataTable`: those on the page, which its source makes for their
// places, and the footer with the range of the page, how many rows a page has and the arrows.
//
// https://api.flutter.dev/flutter/material/PaginatedDataTable-class.html
import { rows } from "./table-rows.mjs";

const isCount = (value) => Number.isInteger(value) && value >= 0;
/** The facts that hold, each as the number 1. */
const holding = (facts) => Object.fromEntries(Object.entries(facts).filter(([, holds]) => holds).map(([name]) => [name, 1]));

/** The page that the table shows, or `undefined` for numbers that make none. */
function pageOf({ rowCount, isRowCountApproximate = false }, { rowsPerPage = 10, initialFirstRowIndex = 0 }) {
  const [first, size] = [initialFirstRowIndex ?? 0, rowsPerPage];
  if (![rowCount, first, size].every(isCount) || size === 0 || first % size !== 0 || first > rowCount) return;
  const isLast = !isRowCountApproximate && first + size >= rowCount;
  const last = isLast ? rowCount : first + size;
  return { first, size, isLast, words: `${first + 1}–${last} of ${isRowCountApproximate ? "about " : ""}${rowCount}` };
}

export const pagedRowsActions = {
  /** `source` as the producer gives it: how many rows there are, and the `rows` of the page. */
  pagedRows(found, value, { platform, rule, given }) {
    const { rowCount, isRowCountApproximate, rows: shown = [] } = value?.arguments ?? value ?? {};
    const page = pageOf({ rowCount, isRowCountApproximate }, given);
    if (!page || !Array.isArray(shown) || shown.length > page.size) return false;
    if (rows(found, shown, { platform, rule: rule.pagedRows, given: {} }) === false) return false;
    const empty = given.showEmptyRows === false ? 0 : page.size - shown.length;
    (found.slots.content ??= []).push(...Array.from({ length: empty }, () => ({ control: { kind: "table-row" }, content: [], platform })));
    found.slots["page-range"] = [page.words];
    if (given.onRowsPerPageChanged != null) found.slots["page-size"] = [String(page.size)];
    Object.assign(found.numbers, holding({ "lines-below": true, "at-start": page.first === 0, "at-end": page.isLast, "end-buttons": given.showFirstLastButtons === true }));
  },
};
