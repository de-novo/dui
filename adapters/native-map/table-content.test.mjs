// Direct calls captured before migrating the table readers at 508c6f0a7.
// Compare serialized output too. The encounter order of slots and numbers
// feeds later readers, and invalid rows can still leave earlier slots.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { bindingFor } from "./controls.mjs";
import { contentRules } from "./content.mts";
import { styled } from "./widgets.mts";
import { withParts } from "./table-parts.mjs";
import * as actions from "./table-rows.mjs";
import { Missing } from "./missing-fact.mjs";

function read(op, node) {
  const { platform, type, name, arguments: given } = node;
  if (op === "parts") return withParts(node, (one) => styled(platform, one) ?? one.control?.kind ?? contentRules(platform, one.type).exact?.$control?.kind ?? bindingFor(platform, one.type)?.kind);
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
