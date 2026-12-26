import assert from "node:assert/strict";
import test from "node:test";
import { convertView } from "./android-views.mjs";
import { NOTHING } from "./android-kinds.mjs";
import { arrangeModifiers } from "./compose-modifiers.mjs";
import { androidParentRules } from "./android-parents.mjs";
import { androidPartRules } from "./android-parts.mjs";
import { withSurroundings } from "./surroundings.mjs";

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

test("theme scope ends at a slash and substitution returns the original SDK value", () => {
  const paint = { color: [10, 20, 30, 255] };
  const from = { file: "toolbar.xml" };
  const theme = Object.assign(Object.create({ inherited: paint }), { ink: paint });
  const { change } = androidPartRules.themed({
    rule: { on: "popup" }, read: [{ value: "@style/Menu" }],
    around: (key) => { assert.equal(key, "R.style.Menu"); return theme; },
  });
  const missing = { api: "R.attr.inherited" };
  const fact = { on: "popup/title", from, value: [{ api: "R.attr.ink" }, missing] };
  const result = change(fact);
  assert.equal(result.from, from);
  assert.equal(result.value[0], paint);
  assert.equal(result.value[1], missing);
  const other = { ...fact, on: "popupMenu" };
  assert.equal(change(other), other);
});

test("state writes retain opaque values, state identity and duplicate property order", () => {
  const value = { draw() {} };
  value.self = value;
  const state = { enabled: true };
  const { gives } = androidPartRules.stateAnimator({
    rule: { properties: { translationZ: "elevation" } }, like, around: assert.fail,
    given: () => [{ state, sets: { translationZ: 7 } }, { sets: { translationZ: value } }],
  });
  assert.deepEqual(gives.map(({ path, unit }) => [path, unit]), [["R.attr.elevation", "dp"], ["R.attr.elevation", undefined]]);
  assert.equal(gives[0].state, state);
  assert.equal(gives[1].value, value);
  assert.equal(gives[1].state, undefined);
});

test("a missing or malformed divider cannot replace the original list paint", () => {
  const rule = { gives: "R.attr.divider", on: "header" };
  const rows = (facts) => androidPartRules.plainRows({ rule, read: [{ value: false }], facts, like });
  const line = { path: rule.gives, value: { drawable: "shape", size: { height: 5 }, solid: [1, 2, 3, 4] } };
  for (const facts of [[], [line, { path: rule.gives, value: { drawable: "bitmap" } }]])
    assert.throws(() => rows(facts), /The facts do not include the divider of the list/);
  const [result] = rows([line]).gives;
  assert.equal(result.value.size, line.value.size);
  assert.deepEqual(result.value.solid, [0, 0, 0, 0]);
  assert.equal(result.owner, "ListView");
  assert.equal(result.on, "header");
  assert.deepEqual(line.value.solid, [1, 2, 3, 4]);
});

test("a short list and an always visible thumb never need a scrolling signal", () => {
  const get = (count) => androidPartRules.fastScroll({
    rule: { gives: "visible", items: "count", shown: "shown", pages: 4 }, like,
    given: () => true, near: () => true,
    around: (key) => key === "count" ? count : key === "shown" ? 10 : assert.fail("unexpected scrolling read"),
  }).gives[0].value;
  assert.equal(get(39), "gone");
  assert.equal(get(40), "visible");
  assert.throws(() => get("40"), /count is not one number/);
  assert.deepEqual(androidPartRules.fastScrollTrack({ rule: {}, given: () => "inside", around: assert.fail, like }), {});
  assert.throws(() => androidPartRules.fastScrollTrack({ rule: {}, given: () => "outside", around: assert.fail, like }), /midpoint and inside/);
});

test("only matching links read the supplied color, once per link and after its underline", () => {
  const calls = [];
  const rule = { links: "links", color: "paint", gives: "textColor" };
  const input = {
    rule, given: () => "web",
    around: (key) => { calls.push(key); return key === "links" ? [{ kind: "email" }, { kind: "web" }, { kind: "web" }] : [1, 2, 3, 4]; },
    like: (path, value, more) => { calls.push([path, more.on]); return like(path, value, more); },
  };
  androidPartRules.foundLinks(input);
  assert.deepEqual(calls, ["links", ["model", "link-1"], "paint", ["textColor", "link-1"], ["model", "link-2"], "paint", ["textColor", "link-2"]]);
  assert.deepEqual(androidPartRules.foundLinks({ ...input, given: () => "none", around: assert.fail }), {});
  assert.throws(() => androidPartRules.foundLinks({ ...input, around: () => ({}) }), /links is not a list of links/);
});

const android = (name, value, extra) => ({ platform: "Android", path: "R.attr." + name, value, ...extra });

test("a replacement uses the original owner and source and drops only shadow paths", () => {
  const from = { file: "card.xml" };
  const owner = "Card";
  const outline = android("outlineProvider", "none", { from, owner });
  const other = android("alpha", 0.5);
  const result = withSurroundings([android("elevation", 8), outline, other, android("translationZ", 3)]);
  assert.equal(result.length, 2);
  assert.equal(result[0].from, from);
  assert.equal(result[0].owner, owner);
  assert.equal(result[0].path, "R.attr.elevation");
  assert.equal(result[0].value, 0);
  assert.equal(result[1], other);
});

test("the neutral is requested only for a dark scrim and a failed lookup keeps the supplied paint", () => {
  const from = { file: "theme.xml" };
  const contrast = android("enforceStatusBarContrast", true, { from });
  const light = android("windowLightStatusBar", true);
  const color = android("statusBarColor", [0, 0, 0, 0]);
  const [failed, original] = withSurroundings([contrast, color]);
  assert.match(failed.problem, /android.R.color.system_neutral2_900$/);
  assert.equal(failed.from, from);
  assert.deepEqual(original, color);
  const result = withSurroundings([contrast, light, color]);
  assert.equal(result.length, 1);
  assert.equal(result[0].from, from);
  assert.equal(result[0].on, "statusBar");
  assert.deepEqual(result[0].value, [255, 255, 255, 230]);
  const [dark] = withSurroundings([contrast, color], [{ platform: "Android", path: "android.R.color.system_neutral2_900", value: [28, 30, 35, 255] }]);
  assert.deepEqual(dark.value, [28, 30, 35, 128]);
});

test("the last font on an existing file retains its slot and the first declaration's source", () => {
  const from = { file: "font.xml" };
  const facts = [
    android("font", "@font/old", { on: "a", from }),
    android("font", "@font/other", { on: "b" }),
    android("ttcIndex", 3, { on: "a" }),
    android("font", "@font/new", { on: "a" }),
  ];
  const [failed] = withSurroundings(facts);
  assert.match(failed.problem, /font.familyName@@font\/new#3$/);
  assert.equal(failed.from, from);
  const [choice] = withSurroundings(facts, [{ platform: "Android", path: "font.familyName", on: "@font/new#3", value: "Chosen" }]);
  assert.equal(choice.value, "Chosen");
  assert.equal(choice.from, from);
  assert.equal(choice.on, undefined);
});

test("picture and cursor values survive the exceptional-number boundary", () => {
  const picture = (height) => androidPartRules.ratioOfPicture({
    rule: { picture: "picture" }, given: () => true, around: () => ({ width: 4, height }), like,
  }).gives[0].model;
  assert.equal(picture(-0).value.value, -Infinity);
  assert.throws(() => picture(undefined), /the height of the picture is not one number/);
  const cursor = (solid) => androidPartRules.cursorBox({
    given: () => ({ drawable: "shape", solid, size: { width: { value: 1.2345678, unit: "px" } } }), like,
  }).gives.map(({ model }) => model);
  assert.deepEqual(cursor([1, 2, 3, 255]), [
    { property: "caretColor", value: { kind: "color", value: "#010203ff" } },
    { property: "caretWidth", value: { kind: "length", value: 1.234568, unit: "px" } },
  ]);
  assert.deepEqual(cursor([1, 2, 300, 255])[0].value, { kind: "color", value: undefined });
  assert.throws(() => cursor("red"), /cursor of one color/);
});
