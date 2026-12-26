// Direct calls captured before migrating the table readers at 508c6f0a7.
// Compare serialized output too. The encounter order of slots and numbers
// feeds later readers, and invalid rows can still leave earlier slots.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { contentRules } from "./content.mts";
import * as actions from "./tables.mts";
import { Missing } from "./missing-fact.mjs";

function read(op, node) {
  const { platform, type, name, arguments: given } = node;
  if (op === "parts") return actions.withParts(node);
  const rule = contentRules(platform, type).exact[name];
  const found = { slots: {}, numbers: {}, states: [] };
  try {
    found.ok = actions[op](found, given[name], { platform, name, rule, given }) !== false;
  } catch (error) {
    if (!(error instanceof Missing)) throw error;
    found.missing = error.message;
  }
  return found;
}

const cases = new URL("../../crates/dui-native-map/tests/table_content.jsonl", import.meta.url);
for (const [i, line] of readFileSync(cases, "utf8").trim().split("\n").entries()) {
  const [op, node, expected] = JSON.parse(line);
  test("table content " + (i + 1) + " " + node.type + " " + op, () => {
    assert.equal(JSON.stringify(read(op, node)), JSON.stringify(expected));
  });
}

test("section lookup uses style, explicit kind, class content and then binding", () => {
  const subviews = [
    { type: "SwiftUI.Picker", arguments: { pickerStyle: "navigationLink" }, control: { kind: "title" } },
    { type: "UIKit.UITableViewCell", control: { kind: "title" } },
    { type: "UIKit.UISearchSuggestion" },
    { type: "UIKit.UITableViewCell" },
    { type: "App.Custom" },
  ];
  const table = actions.withParts({ platform: "ios", type: "UIKit.UITableView", arguments: { subviews } });
  const line = { variant: "plain", numbers: { line: 1 } };
  assert.deepEqual(table.arguments.subviews.map((one) => one.gives), [line, undefined, line, line, undefined]);
});

test("a supplied null stops cell lookup while an absent result allows the next argument", () => {
  const rule = { rows: ["first", "second"] };
  for (const [given, valid] of [[{}, true], [{ first: undefined }, true], [{ first: null }, false]]) {
    const found = { slots: {}, numbers: {}, states: [] };
    const values = [{ type: "Cell", arguments: { ...given, second: "B" } }];
    const result = actions.rows(found, values, { platform: "flutter", rule, given: {} });
    assert.equal(result !== false, valid);
    assert.equal(Object.hasOwn(found.slots, "content"), valid);
    if (valid) assert.deepEqual(found.slots.content[0].content, ["B"]);
  }
});
