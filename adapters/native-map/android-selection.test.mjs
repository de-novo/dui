import assert from "node:assert/strict";
import test from "node:test";
import { convertView } from "./android-views.mjs";
import { NOTHING } from "./android-kinds.mjs";
import { arrangeModifiers } from "./compose-modifiers.mjs";
import { androidParentRules } from "./android-parents.mjs";
import { androidPartRules } from "./android-parts.mjs";

const like = (path, value, more) => ({ path, value, ...more });
const dp = (value) => ({ kind: "length", value, unit: "dp" });
const keyword = (value) => ({ kind: "keyword", value });

test("text gravity keeps physical edges and a frame needs direction to resolve them", () => {
  const options = { owner: "android.widget.Button", target: "textAlign", siblings: () => assert.fail("text has no orientation dependency") };
  assert.deepEqual(convertView("viewGravity", "\ufeffleft | top", undefined, options), keyword("left"));
  assert.equal(convertView("viewGravity", "\u0085left | top", undefined, options), undefined);
  const frame = { container: { tag: "FrameLayout" }, target: "justifySelf" };
  assert.equal(convertView("layoutGravity", "left", undefined, frame), undefined);
  assert.deepEqual(convertView("layoutGravity", "left", undefined, { ...frame, direction: "rtl" }), keyword("end"));
  assert.equal(convertView("layoutGravity", "top", undefined, frame), NOTHING);
});

test("baseline selection stops reading siblings when a column cannot align baselines", () => {
  const reads = [];
  const siblings = (key, options) => { reads.push([key, options]); return { value: "vertical" }; };
  assert.equal(convertView("baselineAligned", true, undefined, { owner: "LinearLayout", siblings }), NOTHING);
  assert.deepEqual(reads, [["Android/R.attr.orientation", { own: true }]]);
});

test("a null divider clears thickness but a missing divider does not", () => {
  const options = { owner: "ListView", axis: "vertical", aspect: "thickness" };
  assert.deepEqual(convertView("divider", null, undefined, options), dp(0));
  for (const v of [undefined, NaN, { solid: [1, 2, 3, 4], stroke: {} }]) assert.equal(convertView("divider", v, undefined, options), undefined);
  assert.equal(convertView("divider", [1, 2, 3, 4], undefined, options), NOTHING);
});

test("a tint needs a plain background and keeps its alpha", () => {
  const siblings = (key) => key.endsWith(".background") ? { value: { solid: [0, 0, 0, 128] } } : undefined;
  assert.deepEqual(convertView("backgroundTint", [1, 2, 3, 128], undefined, { siblings }), { kind: "color", value: "#01020340" });
  assert.equal(convertView("backgroundTint", [1, 2, 3, 128], undefined, {}), undefined);
});

test("explicit zero elevation can change units, a nonzero base cannot", () => {
  const raised = (value) => convertView("raisedBy", 2, "dp", { siblings: () => ({ value, unit: "px" }) });
  assert.deepEqual(raised(0), dp(2));
  assert.equal(raised(1), undefined);
});

test("outer padding reduces the size, retains its source and becomes a margin", () => {
  const input = "Compose/androidx.compose.foundation.layout.PaddingKt.padding";
  const facts = ["width", "padding", "background"].map((path) => ({ path }));
  const results = ["width", "paddingStart", "background"].map((property, index) => ({
    input, index, style: { from: facts[index], property, value: [dp(32), dp(8), keyword("clear")][index] },
  }));
  const out = arrangeModifiers(results, facts);
  assert.deepEqual(out.results[0].style.value, dp(24));
  assert.equal(out.results[1].style.property, "marginStart");
  assert.equal(out.results[1].style.from, facts[1]);
  assert.equal(out.facts[1].path, "outer padding");
  assert.equal(out.facts[0], facts[0]);
});

test("a hidden column consumes no room and an out-of-range column returns its share", () => {
  const rule = { columns: "cols", width: "room", gives: { width: "w", visibility: "v" } };
  const given = (name) => ({ collapseColumns: "1", stretchColumns: "0,2,6" })[name];
  const result = androidParentRules.tableColumns({ rule, given, around: (k) => k === "cols" ? [10, 20, 30] : 100, like });
  assert.deepEqual(result.gives.map((x) => [x.on, x.value]), [["column-2", "gone"], ["column-1", 40], ["column-3", 60]]);
});

test("a clipped drawable can expose half an odd pixel at each end", () => {
  const rule = { level: "level", bounds: "bounds" };
  const around = (key) => key === "level" ? 5000 : { width: 5, height: 2 };
  const { gives } = androidPartRules.clippedByLevel({ rule, given: () => "horizontal", near: () => "center", like, around });
  const { inset } = gives[0].model.value.clips[0].shape;
  assert.deepEqual(inset.left, { value: 1.25, unit: "px" });
  assert.deepEqual(inset.left, inset.right);
});
