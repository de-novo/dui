import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const column = (title, given) => ({ type: "SwiftUI.TableColumn", arguments: { _: title, ...given } });
const convert = (given) => controlTree({ platform: "ios", type: "SwiftUI.Table", location, arguments: given }, () => ({}));
const textsOf = (row) => row.children.map(({ parts }) => parts[0].value);
const people = [{ id: "a", name: { first: "Ada" } }, { id: "b", name: { first: "Bob" } }];

test("a column reads the value at its key path, or what its closure made for each row", () => {
  const columns = [column("Name", { value: "\\Person.name.first" }), column("Seat", { content: ["1", "2"] })];
  const { children: rows } = convert({ _: people, columns, selection: ["b"] });
  assert.deepEqual(rows.map(textsOf), [["Name", "Seat"], ["Ada", "1"], ["Bob", "2"]]);
  assert.deepEqual(rows.map(({ control }) => control.state), [undefined, undefined, ["selected"]]);
});

test("rows inside a closed row stay out of the table", () => {
  const row = (entry, more) => ({ type: "SwiftUI.TableRow", arguments: { _: entry, ...more } });
  const table = (isExpanded) => convert({ columns: [column("Name", { value: "name.first" })], rows: [row(people[0], { isExpanded, content: [row(people[1])] })] });
  assert.deepEqual(table(false).children.map(textsOf), [["Name"], ["Ada"]]);
  assert.deepEqual(table(true).children.at(-1).control.numbers, { depth: 1 });
});

test("a value that is no content leaves the columns open", () => {
  const { unresolvedStyle } = convert({ _: people, columns: [column("Name", { value: "name" })] });
  assert.match(unresolvedStyle[0].reason, /The argument columns of SwiftUI.Table/);
});
