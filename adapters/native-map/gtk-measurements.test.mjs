import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import rules from "../../rules/input/native-surroundings.v1.json" with { type: "json" };
import { gtkSizeRules } from "./gtk-context.mts";
import { Missing } from "./missing-fact.mts";
import { withSurroundings } from "./surroundings.mts";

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

// Use the same converter as the GTK host's style proofs.
const gtkFact = ([path, value, extra]) => ({
  platform: "GTK", path, value, ...extra,
  from: { syntax: "inline", text: path, location: { file: "view.ui", line: 1, column: 1, start: 0, end: 1 } },
});
const convert = (facts, around = []) => convertElement(facts.map(gtkFact), undefined, { around: around.map(gtkFact) });
const styles = (result) => {
  assert.deepEqual(result.unresolvedStyle ?? [], []);
  return Object.fromEntries(result.style.map(({ property, value }) => [property, value.value]));
};

test("numeric GTK values and C constants reach the same declarations as the SDK nicks", () => {
  for (const [path, number, constant, nick] of [
    ["Box.baseline-position", 0, "GTK_BASELINE_POSITION_TOP", "top"],
    ["ScrolledWindow.window-placement", 1, "GTK_CORNER_BOTTOM_LEFT", "bottom-left"],
    ["Popover.position", 3, "GTK_POS_BOTTOM", "bottom"],
    ["MenuButton.direction", 0, "GTK_ARROW_UP", "up"],
    ["Picture.content-fit", 3, "GTK_CONTENT_FIT_SCALE_DOWN", "scale-down"],
    ["Label.ellipsize", 3, "PANGO_ELLIPSIZE_END", "end"],
    ["Label.wrap-mode", 0, "PANGO_WRAP_WORD", "word"],
    ["TextView.wrap-mode", 0, "GTK_WRAP_NONE", "none"],
    ["CellRendererText.alignment", 1, "PANGO_ALIGN_CENTER", "center"],
    ["TextTag.style", 2, "PANGO_STYLE_ITALIC", "italic"],
    ["Settings.gtk-font-rendering", 0, "GTK_FONT_RENDERING_AUTOMATIC", "automatic"],
  ]) {
    const expected = convert([[path, nick]]);
    assert.ok(Object.keys(styles(expected)).length, path);
    for (const value of [number, constant]) assert.deepEqual(convert([[path, value]]), expected, path);
  }
});

test("nested box arguments keep indices unitless and orientation decides the missing baseline", () => {
  const box = (orientation, index) => styles(convert([["Widget.layout-manager", {
    api: "Gtk.BoxLayout", args: { orientation, "baseline-position": 0, "baseline-child": index, spacing: 7 },
  }]]));
  assert.deepEqual(box(1, -1), { display: "flex", direction: "column", baselineGroupPosition: "top", baselineChild: "none", gap: 7 });
  assert.equal(box(0, -1).baselineChild, "auto");
  assert.equal(box("GTK_ORIENTATION_VERTICAL", 0).baselineChild, 0);
  assert.deepEqual(styles(convert([["Label.natural-wrap-mode", 0]])), {});
  assert.equal(styles(convert([["Label.natural-wrap-mode", 2], ["Widget.halign", 1, { parent: "vertical" }]],
    [["Pango.Layout.word-wrapped-width", 87]])).maxWidth, 87);
  assert.ok(convert([["Label.natural-wrap-mode", 3]]).unresolvedStyle.length);
});

test("show flags and tab alignment preserve zero, text direction and missing inputs", () => {
  const marks = (value) => convert([["TextTag.show-spaces", value]]);
  assert.equal(styles(marks(0)).invisibleCharacterMarks, "none");
  assert.equal(styles(marks(7)).invisibleCharacterMarks, "spaces tabs separators line-breaks ignorables");
  assert.deepEqual(marks("PANGO_SHOW_SPACES | PANGO_SHOW_LINE_BREAKS"), marks(3));
  for (const value of [8, -1, 0.25, "none|spaces", ["spaces", "unknown"]]) assert.ok(marks(value).unresolvedStyle.length);
  const tabs = { positionsInPixels: false, tabs: [
    { alignment: 0, location: 10240 }, { alignment: "PANGO_TAB_RIGHT", location: 20480 },
    { alignment: 2, location: 30720 }, { alignment: "Pango.TabAlign.DECIMAL", location: 40960 },
  ] };
  assert.equal(styles(convert([["Label.tabs", tabs, { direction: "rtl" }]])).tabStops, "end 10px, start 20px, center 30px, decimal 40px");
  assert.ok(convert([["Label.tabs", tabs]]).unresolvedStyle.length);
  assert.equal(styles(convert([["TextTag.tabs", null]])).tabStops, "none");
});

test("the chooser accepts flag lists but the dialog only accepts a single level", () => {
  const chooser = (value) => convert([["FontChooser.level", value]]);
  assert.deepEqual(chooser(["GTK_FONT_CHOOSER_LEVEL_STYLE", "size"]), chooser(3));
  assert.deepEqual(chooser(0).parts.map(({ on }) => on), ["faces", "size", "variations", "features"]);
  assert.ok(chooser(16).unresolvedStyle.length);
  assert.ok(convert([["FontDialogButton.level", 4]]).unresolvedStyle.length);
  assert.deepEqual(convert([["FontDialogButton.level", 2]]).parts.map(({ on }) => on), ["dialog/features"]);
});

test("provider order breaks specificity ties independently of class and fact order", () => {
  const width = (value) => [["min-width", value, { unit: "px" }]];
  const sheet = ["CssProvider.rules", {
    "button.suggested-action.pill": width(86), ".pill": width(40),
    "button.pill, .pill": width(61), "button": width(24), ".suggested-action": width(54),
    ".other > button": width(200), "button:hover": width(300), "entry.pill": width(400),
  }];
  for (const classes of [["pill", "suggested-action"], ["suggested-action", "pill"]]) {
    const facts = [["Widget.css-classes", classes], ["Widget.css-name", "button"]];
    for (const order of [facts, facts.toReversed()]) {
      const result = convert(order, [sheet]);
      assert.equal(styles(result).minWidth, 86);
      assert.deepEqual(result.style.map(({ value }) => value.value), [24, 40, 54, 61, 86]);
      assert.equal(result.style.at(-1).from.text, "Widget.css-classes");
    }
    assert.equal(styles(convert([facts[0]], [sheet])).minWidth, 54);
  }
  const split = convert([["Widget.css-name", "button"], ["Widget.css-classes", ["pill"], { on: "icon" }]], [sheet]);
  assert.equal(styles(split).minWidth, 24);
  assert.equal(styles(split.parts[0]).minWidth, 61);
  assert.equal(split.parts[0].on, "icon");
});

test("GTK method arguments reach the same parts and dependent properties as direct writes", () => {
  const label = convert([
    ["Label.set_lines", 3, { owner: "Gtk.Label" }],
    ["Label.set_ellipsize", { api: "Pango.EllipsizeMode.END" }],
    ["Label.set_xalign", 0.5],
  ]);
  assert.equal(styles(label).maxLines, 3);
  assert.equal(styles(label).textAlign, "center");
  assert.equal(label.style.find(({ property }) => property === "maxLines").from.text, "Label.set_lines");
  const cells = convert([
    ["CellRenderer.set_padding", { xpad: 2, ypad: 4 }, { owner: "GtkCellRendererText" }],
    ["CellRenderer.set_alignment", { xalign: 0.5, yalign: 1 }],
    ["CellRenderer.set_fixed_size", { width: 32, height: 16 }],
  ]);
  assert.deepEqual(styles(cells), {
    paddingStart: 2, paddingEnd: 2, paddingTop: 4, paddingBottom: 4,
    justifyContent: "center", alignItems: "end", width: 32, height: 16, boxSizing: "border-box",
  });
  const chooser = convert([["FontChooser.set_font_desc", { weight: 700 }, { owner: "GtkFontButton", on: "box", state: "hover" }]]);
  assert.equal(chooser.parts[0].on, "box/preview");
  assert.equal(chooser.parts[0].state, "hover");
  assert.equal(styles(chooser.parts[0]).fontWeight, 700);
});

test("GTK later writes clear only the affected member, part and state", () => {
  const result = convert([
    ["Widget.set_size_request", { width: 80, height: 30 }],
    ["Widget.width-request", -1],
    ["Widget.set_visible", false],
    ["Widget.visible", true],
    ["Widget.set_visible", false, { state: "disabled", on: "icon" }],
    ["Widget.visible", false, { state: "hover" }],
    ["Widget.set_visible", true, { state: "hover" }],
  ]);
  assert.deepEqual(styles(result), { minHeight: 30, boxSizing: "border-box" });
  const disabled = result.parts.find(({ state }) => state === "disabled");
  assert.equal(disabled.on, "icon");
  assert.equal(styles(disabled).display, "none");
  assert.ok(result.parts.every((part) => part === disabled || !part.style.length));
  assert.deepEqual(styles(convert([["Label.set_attributes", [{ type: "weight", value: 700 }]], ["Label.set_attributes", null]])), {});
  assert.deepEqual(styles(convert([["Paned.position", 12, { unit: "dp" }], ["Paned.set_position", -1]])), {});
});

test("a malformed GTK call cannot contribute a partial pair or a guessed default", () => {
  for (const item of [
    ["Widget.set_size_request", { width: 44 }],
    ["Widget.set_size_request", { width: 44, height: -3 }],
    ["CellRenderer.set_padding", { xpad: 4, ypad: 3.5 }],
    ["Widget.set_margin_top", 12, { owner: "GtkGridLayout" }],
    ["Label.set_attributes", [{ type: "weight", value: 700 }], { owner: "GtkEntry" }],
    ["Widget.set_opacity", undefined],
    ["Label.set_wrap_mode", "GTK_WRAP_CHAR"],
  ]) {
    const result = convert([item]);
    assert.ok(result.unresolvedStyle.length, item[0]);
    assert.ok(result.style.every(({ value }) => value.kind === "unresolved"), item[0]);
  }
});
