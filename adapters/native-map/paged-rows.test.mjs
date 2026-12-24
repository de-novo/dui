import assert from "node:assert/strict";
import test from "node:test";
import { pagedRowsActions } from "./paged-rows.mjs";

const rule = { pagedRows: { rows: ["child"], cells: "cells" } };
const row = (text) => ({ type: "material.DataRow", arguments: { cells: [{ type: "material.DataCell", arguments: { child: text } }] } });
function shown(source, given) {
  const found = { numbers: {}, slots: {} };
  const answer = pagedRowsActions.pagedRows(found, source, { platform: "flutter", rule, given });
  return answer === false ? false : { ...found.numbers, range: found.slots["page-range"][0], size: found.slots["page-size"]?.[0], rows: found.slots.content.map(({ content }) => content[0] ?? null) };
}

test("a page has its rows, its range and the arrows that lead on", () => {
  assert.deepEqual(shown({ rowCount: 5, rows: [row("c"), row("d")] }, { rowsPerPage: 2, initialFirstRowIndex: 2, onRowsPerPageChanged: "f" }), {
    "lines-below": 1, range: "3–4 of 5", size: "2", rows: ["c", "d"],
  });
});

test("the last page keeps the height of its rows unless the app says otherwise", () => {
  const source = { rowCount: 3, rows: [row("c")] };
  const last = { "lines-below": 1, "at-end": 1, range: "3–3 of 3", size: undefined };
  assert.deepEqual(shown(source, { rowsPerPage: 2, initialFirstRowIndex: 2 }), { ...last, rows: ["c", null] });
  assert.deepEqual(shown(source, { rowsPerPage: 2, initialFirstRowIndex: 2, showEmptyRows: false }), { ...last, rows: ["c"] });
});

test("a count that is a guess leaves the way on open", () => {
  assert.deepEqual(shown({ rowCount: 2, isRowCountApproximate: true, rows: [] }, { rowsPerPage: 2 }), { "lines-below": 1, "at-start": 1, range: "1–2 of about 2", size: undefined, rows: [null, null] });
});

test("numbers that make no page stay open", () => {
  assert.equal(shown({ rows: [] }, {}), false);
  assert.equal(shown({ rowCount: 5, rows: [] }, { rowsPerPage: 2, initialFirstRowIndex: 1 }), false);
  assert.equal(shown({ rowCount: 5, rows: [row("a"), row("b")] }, { rowsPerPage: 1 }), false);
});
