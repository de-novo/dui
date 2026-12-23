import assert from "node:assert/strict";
import { test } from "node:test";
import { columnCells } from "./column-cells.js";

const cells = (...ids: string[]) => ids.map((id) => ({ id }));
const ids = (list: { id: string }[]) => list.map((cell) => cell.id);

test("a committed cell that is no longer derived fails unless it is named", () => {
  const derived = cells("style.float=left");
  const committed = ["style.float=left", "style.float=right"];
  assert.throws(() => columnCells(derived, committed, []), /1 cells .*\nstyle\.float=right/s);
  assert.deepEqual(ids(columnCells(derived, committed, ["style.float=right"])), [
    "style.float=left",
  ]);
});

test("naming a cell that did not go is an error", () => {
  const derived = cells("style.float=left");
  assert.throws(
    () => columnCells(derived, ["style.float=left"], ["style.float=left"]),
    /did not go: style\.float=left/,
  );
});

test("committed cells keep their order and a new one follows the one it is derived after", () => {
  const derived = cells("style.a=1", "style.a=new", "style.a=newer", "style.a=2", "style.b=1");
  assert.deepEqual(ids(columnCells(derived, ["style.a=2", "style.a=1", "style.b=1"], [])), [
    "style.a=2",
    "style.a=1",
    "style.a=new",
    "style.a=newer",
    "style.b=1",
  ]);
});
