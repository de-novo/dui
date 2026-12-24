import assert from "node:assert/strict";
import { test } from "node:test";
import { controlTree } from "./controls.mjs";

/** The texts of the toolbar for a misspelled word, and what it leaves open. */
function toolbar(type, suggestions, environment) {
  const node = controlTree({ platform: "flutter", type, arguments: { suggestions }, environment, location: { file: "main.dart", line: 1, column: 1 } }, () => ({ style: [], unresolvedStyle: [] }));
  return [(node.children ?? []).map(({ parts }) => parts[0].value), (node.unresolvedStyle ?? []).length];
}

test("a toolbar shows three suggestions at most, and says when there are none", () => {
  const cupertino = "cupertino.CupertinoSpellCheckSuggestionsToolbar.editableText";
  assert.deepEqual(toolbar(cupertino, ["plan", "plane", "planet", "plant"]), [["plan", "plane", "planet"], 0]);
  assert.deepEqual(toolbar(cupertino, []), [["No Replacements Found"], 0]);
  assert.deepEqual(toolbar("material.SpellCheckSuggestionsToolbar.editableText", ["plan"]), [["plan", "DELETE"], 0]);
  // The spell checker of the device was not asked.
  assert.equal(toolbar(cupertino, "App.check")[1], 1);
});
