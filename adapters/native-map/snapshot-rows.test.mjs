// Which cells of an outline show.
import assert from "node:assert/strict";
import { test } from "node:test";
import { outlineRows } from "./snapshot-rows.mjs";

const item = (name, ...items) => ({ item: name, cell: name, items });
const fruit = [item("Fruit", item("Citrus", item("Lemon"))), item("Bread")];

test("an item shows when every item around it is expanded", () => {
  assert.deepEqual(outlineRows(fruit, []), ["Fruit", "Bread"]);
  assert.deepEqual(outlineRows(fruit, ["Citrus"]), ["Fruit", "Bread"]);
  assert.deepEqual(outlineRows(fruit, ["Fruit"]), ["Fruit", "Citrus", "Bread"]);
  assert.deepEqual(outlineRows(fruit, ["Fruit", "Citrus"]), ["Fruit", "Citrus", "Lemon", "Bread"]);
});

test("an item without its cell is no row, at any depth", () => {
  assert.equal(outlineRows([item("Fruit", { item: "Apple" })], []), undefined);
  assert.equal(outlineRows("closure", []), undefined);
});
