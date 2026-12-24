// The rows of a Flutter `PaginatedDataTable`: those on the page, which its source makes for their
// places, and the footer with the range of the page, how many rows a page has and the arrows.
//
// https://api.flutter.dev/flutter/material/PaginatedDataTable-class.html
import { rows } from "./table-rows.mjs";

/** The numbers of rows that the footer offers without others of the application. */
const USUAL_SIZES = [10, 20, 50, 100];

const isCount = (value) => Number.isInteger(value) && value >= 0;
/** The facts that hold, each as the number 1. */
const holding = (facts) => Object.fromEntries(Object.entries(facts).filter(([, holds]) => holds).map(([name]) => [name, 1]));

/** What the footer says about the page, in the language of the app. */
function rangeOf({ firstRow, lastRow, rowCount }, isGuess, say) {
  const values = Object.fromEntries(Object.entries({ firstRow, lastRow, rowCount }).map(([name, value]) => [name, String(value)]));
  return say(`material.pageRowsInfoTitle${isGuess ? "Approximate" : ""}`, values);
}

/** The page that the table shows, or `undefined` for numbers that make none. */
function pageOf({ rowCount, isRowCountApproximate = false }, { rowsPerPage = 10, initialFirstRowIndex = 0 }, say) {
  const [first, size] = [initialFirstRowIndex ?? 0, rowsPerPage];
  if (![rowCount, first, size].every(isCount) || size === 0 || first % size !== 0 || first > rowCount) return;
  const isLast = !isRowCountApproximate && first + size >= rowCount;
  const last = isLast ? rowCount : first + size;
  return { first, size, isLast, words: rangeOf({ firstRow: first + 1, lastRow: last, rowCount }, isRowCountApproximate, say) };
}

/** The number of rows that takes the most room in the list of the footer, which is as wide as all
 * its entries: those that the table has enough rows for. */
function widestOf(sizes, size, rowCount) {
  const offered = sizes.filter((one) => one <= rowCount || one === size).map(String);
  return offered.reduce((widest, one) => (one.length > widest.length ? one : widest), String(size));
}

export const pagedRowsActions = {
  /** `source` as the producer gives it: how many rows there are, and the `rows` of the page. */
  pagedRows(found, value, { platform, rule, given, speaker }) {
    const { rowCount, isRowCountApproximate, rows: shown = [] } = value?.arguments ?? value ?? {};
    const page = pageOf({ rowCount, isRowCountApproximate }, given, speaker.say);
    if (!page || !Array.isArray(shown) || shown.length > page.size) return false;
    if (rows(found, shown, { platform, rule: rule.pagedRows, given: {} }) === false) return false;
    const empty = given.showEmptyRows === false ? 0 : page.size - shown.length;
    (found.slots.content ??= []).push(...Array.from({ length: empty }, () => ({ control: { kind: "table-row" }, content: [], platform })));
    found.slots["page-range"] = [page.words];
    if (given.onRowsPerPageChanged != null) {
      const sizes = given.availableRowsPerPage ?? USUAL_SIZES;
      if (!Array.isArray(sizes) || !sizes.every(isCount)) return false;
      const widest = widestOf(sizes, page.size, rowCount);
      found.slots["page-size"] = [String(page.size)];
      if (widest.length > String(page.size).length) found.slots["page-size-widest"] = [widest];
      // The look has the usual word.
      if (speaker.isKnown("material.rowsPerPageTitle")) found.slots["page-size-label"] = [speaker.say("material.rowsPerPageTitle")];
    }
    Object.assign(found.numbers, holding({ "lines-below": true, "at-start": page.first === 0, "at-end": page.isLast, "end-buttons": given.showFirstLastButtons === true }));
  },
};
