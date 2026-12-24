import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const convert = (type, args) => controlTree({ platform: "flutter", type: `cupertino.${type}`, arguments: args, location }, () => ({ style: [], unresolvedStyle: [] }));
const band = (name) => ({ type: "widgets.Text", arguments: { data: name } });
const DAY = "2025-01-10T09:30";
const picker = (more, bands = ["a", "b", "c"].map(band)) => convert("CupertinoDatePicker", { initialDateTime: DAY, mode: "date", selectionOverlayBuilder: { result: bands }, ...more });
/** The wheel and the view of each band. */
const bandsOf = ({ control, children }) =>
  Object.entries(control.slots)
    .filter(([slot]) => slot.endsWith("-selection"))
    .map(([slot, [id]]) => `${slot.replace("-selection", "")} ${children.find((child) => child.id === id).children[0].parts[0].value}`);
const reasons = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);

test("each wheel has the band that the builder made for its column", () => {
  const shown = picker({});
  assert.deepEqual(bandsOf(shown), ["day b", "month a", "year c"]);
  assert.equal(shown.control.numbers.banded, 1);
  assert.deepEqual(reasons(shown), []);
});

test("the columns follow the order of the date", () => {
  assert.deepEqual(bandsOf(picker({ dateOrder: "ymd" })), ["day c", "month b", "year a"]);
});

test("a column without a band has none, and the usual band is gone", () => {
  const shown = picker({}, [null, band("b"), null]);
  assert.deepEqual(bandsOf(shown), ["day b"]);
  assert.equal(shown.control.numbers.banded, 1);
});

test("code that was not run, or that answers for other columns, stays open", () => {
  assert.match(reasons(picker({ selectionOverlayBuilder: "bandOf" }))[0], /selectionOverlayBuilder .* returns is not known/);
  assert.match(reasons(picker({}, [band("a")]))[0], /selectionOverlayBuilder/);
});
