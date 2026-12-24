import assert from "node:assert/strict";
import test from "node:test";
import { speakerAt } from "./local-words.mjs";
import { pagedRowsActions } from "./paged-rows.mjs";

const rule = { pagedRows: { rows: ["child"], cells: "cells" } };
const row = (text) => ({ type: "material.DataRow", arguments: { cells: [{ type: "material.DataCell", arguments: { child: text } }] } });
function shown(source, given, environment) {
  const found = { numbers: {}, slots: {} };
  const answer = pagedRowsActions.pagedRows(found, source, { platform: "flutter", rule, given, speaker: speakerAt(environment) });
  return answer === false ? false : { ...found.numbers, range: found.slots["page-range"][0], size: found.slots["page-size"]?.[0], ...(found.slots["page-size-label"] && { label: found.slots["page-size-label"][0] }), rows: found.slots.content.map(({ content }) => content[0] ?? null) };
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

test("the footer speaks the language of the app", () => {
  const source = { rowCount: 5, rows: [row("c"), row("d")] };
  const given = { rowsPerPage: 2, initialFirstRowIndex: 2, onRowsPerPageChanged: "f" };
  const footer = (...more) => {
    const { range, label } = shown(...more);
    return [label, range];
  };
  assert.deepEqual(footer(source, given, { locale: "de" }), ["Zeilen pro Seite:", "3–4 von 5"]);
  assert.deepEqual(footer({ ...source, isRowCountApproximate: true }, given, { locale: "ko" }), ["페이지당 행 수:", "약 5행 중 3~4행"]);
  assert.deepEqual(footer(source, given), [undefined, "3–4 of 5"]);
});

test("the number of rows has the room of the widest one that the footer offers", () => {
  const widest = (rowCount, given) => {
    const found = { numbers: {}, slots: {} };
    pagedRowsActions.pagedRows(found, { rowCount, rows: [] }, { platform: "flutter", rule, given: { rowsPerPage: 10, onRowsPerPageChanged: "f", ...given }, speaker: speakerAt() });
    return found.slots["page-size-widest"]?.[0];
  };
  assert.equal(widest(120, {}), "100");
  // The table does not offer more rows than it has.
  assert.equal(widest(60, {}), undefined);
  assert.equal(widest(120, { availableRowsPerPage: [10, 25] }), undefined);
});
