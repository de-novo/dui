import assert from "node:assert/strict";
import { test } from "node:test";

import { columnCell, pictureName } from "./column-cells.mjs";

const verdicts = (pictures) => ({ chrome: "Chrome 1", options: ["--line-height", "24"], pictures });
const proven = { cell: "style.color=red", status: "supported", fixture: "fixtures/cells/style.color--red.json" };

test("a cell's picture is named as the comparison names its model", () => {
  assert.equal(pictureName("style.color:hover=red"), "style.color@hover--red");
});

test("a cell is supported only when its picture equals Chrome's", () => {
  const row = columnCell("style.color=red", proven, verdicts({ "style.color--red": "equal" }));
  assert.equal(row.status, "supported");
  assert.equal(row.fixture, proven.fixture);
  assert.equal(row.check, "node adapters/render-gpui/scripts/compare-chrome-pictures.mjs --line-height 24 --filter style.color--red.json");
});

test("a picture that differs fails the assertion and keeps what dui reports", () => {
  const row = columnCell("style.color=red", proven, verdicts({ "style.color--red": "differs; dui reports: color: odd" }));
  assert.deepEqual([row.status, row.reason], ["unsupported", "assertion-failed"]);
  assert.match(row.detail, /differs from Chrome's; dui reports: color: odd$/);
});

test("a value Chrome cannot draw says a proof is missing, not that dui draws nothing", () => {
  const web = { cell: "style.x=y", status: "unsupported", reason: "no-official-renderer-proof" };
  const row = columnCell("style.x=y", web, verdicts({}));
  assert.equal(row.reason, "no-official-renderer-proof");
  assert.match(row.detail, /says nothing about whether dui draws it/);
});

test("an unresolved value is a placeholder whatever the web column says", () => {
  assert.equal(columnCell("style.color=unresolved", undefined, verdicts({})).reason, "placeholder-only");
});

test("a proven web cell without a verdict stops the column", () => {
  assert.throws(() => columnCell("style.color=red", proven, verdicts({})), /no picture verdict/);
});
