import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  CARD_STYLE,
  DECLARED_BODY_FONT,
  applyToStyle,
  operationsFor,
  physicalAnchorMargin,
} from "./operations.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../../..");
const models = join(repo, "experiments/run39-rule-fixtures/evidence/models");

function load(name) {
  return JSON.parse(readFileSync(join(models, name), "utf8"));
}

test("card style is the product declaration", () => {
  const source = readFileSync(join(repo, "apps/canvas/src/features/model/modelDocument.ts"), "utf8");
  assert.equal(source.includes(CARD_STYLE), true);
  assert.equal(source.split(CARD_STYLE).length, 2);
});

test("operations are one declaration and do not embed the archive length", () => {
  const own = readFileSync(new URL("./operations.mjs", import.meta.url), "utf8");
  const harness = readFileSync(new URL("./harness.mjs", import.meta.url), "utf8");
  assert.equal(own.includes("12px"), false);
  assert.equal(harness.includes("12px"), false);
  assert.equal(own.includes("margin-right:"), false);
  const nav = [load("navigation-destination-390.json"), load("navigation-destination-1440.json")];
  const declared = physicalAnchorMargin(nav);
  assert.equal(declared.text, load("navigation-destination-390.json").components[0].root.children[0].style.find((item) => item.value.kind === "unresolved").from.text.replace(/;$/, ""));
  const ops = operationsFor({ "navigation.destination": nav });
  assert.equal(ops["navigation.destination"].intervention.extra, "a{" + declared.property + ":" + declared.value + "}");
  assert.equal(ops["navigation.destination"].inverse.extra, "a{margin-left:" + declared.value + "}");
  assert.equal(ops["text.run"].intervention.extra, "p{margin:revert}");
  assert.equal(ops["text.run"].inverse.extra, "p{margin:unset}");
  assert.equal(ops["list.items"].intervention.extra, "ul{margin:revert}");
  assert.equal(ops["list.items"].inverse.extra, "ul{margin:unset}");
  assert.equal(ops["control.action"].intervention.exact, "button{font:inherit}");
  assert.equal(ops["control.action"].inverse.extra, "button{font:" + DECLARED_BODY_FONT + "}");
  assert.equal(DECLARED_BODY_FONT, "16px system-ui,sans-serif");
  for (const row of Object.values(ops)) {
    const removed = applyToStyle(CARD_STYLE, row.intervention);
    const inverse = applyToStyle(CARD_STYLE, row.inverse);
    if (row.intervention.kind === "remove") {
      assert.equal(removed.styleText.includes("button{font:inherit}"), false);
      assert.equal(removed.styleText.includes("p,pre,ul"), true);
      assert.equal(removed.extra, null);
    } else {
      assert.equal(removed.styleText, CARD_STYLE);
      assert.equal(removed.extra.split("{").length, 2);
      assert.equal(removed.extra.includes(";"), false);
    }
    assert.notEqual(JSON.stringify(removed), JSON.stringify(inverse));
  }
});
