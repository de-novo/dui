import assert from "node:assert/strict";
import test from "node:test";
import rules from "../../rules/input/native-surroundings.v1.json" with { type: "json" };
import { gtkSizeRules } from "./gtk-sizes.mjs";
import { Missing } from "./missing-fact.mjs";
import { withSurroundings } from "./surroundings.mjs";

const gtk = rules.platforms.GTK.rules;
const like = (path, value, rest) => ({ path, value, ...rest });

function tracks(widths, { gap = 0, homogeneous = true, calls = [] } = {}) {
  const rule = gtk.find(({ by, even }) => by === "fittingColumns" && even);
  const { gives } = gtkSizeRules.fittingColumns({
    rule, like,
    given: (name) => ({ homogeneous, [rule.limits[0]]: 1, [rule.limits[1]]: 100 })[name],
    around: (name) => name === rule.room ? 100 : widths,
    near: (name) => { calls.push(name); return gap; },
  });
  return gives[1].model.value.tracks.length;
}

test("fitting columns converts every width and never drops a failed measurement", () => {
  for (const width of ["bad", {}, undefined, NaN]) assert.throws(() => tracks([1, width]), { name: "RangeError", message: "Invalid array length" });
  for (const [width, count] of [["29.5", 3], [" 22 ", 4], ["0x20", 3], [[2], 50], [Infinity, 1], [-Infinity, 100], [true, 100], [null, 100]])
    assert.equal(tracks([1, width]), count);
  assert.equal(tracks([10], { gap: "2" }), Math.floor(1002 / 102));
  assert.throws(() => tracks([10], { gap: "bad" }), RangeError);
});

test("FlowBox checks the original list before asking about spacing", () => {
  const calls = [];
  const options = { homogeneous: false, calls };
  for (const widths of [[1, "1"], [{}, {}], [null, undefined], [NaN, 0]])
    assert.throws(() => tracks(widths, options), /Children of different widths/);
  assert.throws(() => tracks([], options), /is not a list of widths/);
  assert.deepEqual(calls, []);
  const one = [5];
  assert.equal(tracks([one, one], options), 20);
  assert.equal(calls.at(-1), "column-spacing");
});

test("tree columns propagate NaN and infinities to the caller", () => {
  const rule = gtk.find(({ by }) => by === "columnWidth");
  const width = (value) => gtkSizeRules.columnWidth({ rule, like, given: () => "autosize", near: () => undefined, around: () => [1, 4.5, value] }).gives[0].value;
  for (const value of [undefined, NaN, "bad"]) assert.ok(Number.isNaN(width(value)));
  assert.equal(width(Infinity), Infinity);
  assert.equal(width(-Infinity), 4.5);
});

test("a broken row leaves a named gap at the original fact", () => {
  const source = { file: "view.ui" };
  const fact = { platform: "GTK", path: "CellView.cell-area-context", value: true, from: source };
  const [failed] = withSurroundings([fact], [{ platform: "GTK", path: "CellAreaContext.cell-widths", value: [[12], null] }]);
  assert.equal(failed.from, source);
  assert.equal(failed.value, undefined);
  assert.equal(failed.problem, "CellAreaContext.cell-widths is not a list of rows of widths");
});

test("a bad second size preserves the first callback and rejects the whole fact", () => {
  for (const by of ["sameSize", "sharedCells"]) {
    const rule = gtk.find((entry) => entry.by === by);
    const calls = [];
    const around = () => by === "sameSize" ? [{ width: 12, height: "bad" }] : [[12, Infinity]];
    const record = (path, value) => calls.push([path, value]);
    assert.throws(() => gtkSizeRules[by]({ rule, read: [{ path: rule.inputs[0] }], given: () => "both", around, like: record }), Missing);
    assert.deepEqual(calls, [[rule.gives.width ?? rule.gives, 12]]);
  }
});

test("the divider uses the supplied position and consumes it only after resolving the resize", () => {
  const rule = gtk.find(({ by }) => by === "panedChange");
  const calls = [];
  const read = (position, end) => gtkSizeRules.panedChange({
    rule, like, given: (key) => key === "resize-start-child" || end,
    near: () => position, around: (name) => name === rule.now ? 12 : 3, take: (key) => calls.push(key),
  }).gives[0].value;
  assert.equal(read("2.5", false), 2.512 - 3);
  assert.ok(Number.isNaN(read("bad", false)));
  assert.throws(() => read(2, true), /share the change/);
  assert.deepEqual(calls, ["position", "position"]);
});
