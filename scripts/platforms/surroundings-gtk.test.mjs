// GTK properties whose meaning comes from the font, other widgets, a style sheet or the
// desktop, and Qt anchors.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const convert = (facts, around = [], platform = "GTK") => convertCase({ platform, facts, around });
const styleOf = (results, on) => Object.fromEntries(results.find((result) => result.on === on)?.style ?? []);
const reason = (results) => results.flatMap(({ open = [] }) => open)[0];
const character = ["Pango.FontMetrics.approximate-char-width", 7.5];
const constraint = (on, fields) => Object.entries(fields).map(([name, value]) => [`Constraint.${name}`, value, { on }]);
const edges = (results, on) => styleOf(results, on).edgeConstraint?.value;

test("the constraints of a layout stand on the widgets that they place", () => {
  const results = convert([
    ...constraint("c-1", { target: "name", "target-attribute": "GTK_CONSTRAINT_ATTRIBUTE_LEFT", source: "super", "source-attribute": "left", constant: 12 }),
    ...constraint("c-2", { target: "name", "target-attribute": "width", relation: "le", "source-attribute": "none", constant: 200, strength: 1000 }),
    ...constraint("c-3", { target: "note", "target-attribute": "height", source: "note", "source-attribute": "width", multiplier: 0.5, constant: -4 }),
  ]);
  assert.equal(edges(results, "name"), '"left = parent.left + 12, width <= 200 @500"');
  assert.equal(edges(results, "note"), '"height = self.width * 0.5 - 4"');
});

test("a constraint without its edge or with an unnamed strength says so", () => {
  assert.match(reason(convert(constraint("c", { target: "name", constant: 2 }))), /the edge that it sets/);
  assert.match(reason(convert(constraint("c", { target: "name", "target-attribute": "left", strength: 77 }))), /no place among the named strengths/);
  assert.match(reason(convert(constraint("c", { "target-attribute": "left" }))), /the widget that it places/);
});

test("the anchors of an item keep their margins", () => {
  const anchors = (facts) => edges(convert(facts.map(([name, value]) => [`Item.anchors.${name}`, value]), [], "Qt"));
  assert.equal(anchors([["right", "parent.right"], ["rightMargin", 8]]), '"right = parent.right - 8"');
  assert.equal(anchors([["left", "icon.right"], ["top", "parent.top"], ["margins", 4], ["topMargin", 10]]), '"left = #icon.right + 4, top = parent.top + 10"');
  // The margins of the edges do not move a center.
  assert.equal(anchors([["centerIn", "parent"], ["margins", 4]]), '"center-x = parent.center-x, center-y = parent.center-y"');
  assert.match(reason(convert([["Item.anchors.left", "right"]], [], "Qt")), /does not name a line/);
});

test("characters are a least width, or the most of a label that does not fill its row", () => {
  assert.equal(styleOf(convert([["Label.width-chars", 10]], [character])).minWidth.value, 75);
  assert.equal(styleOf(convert([["CellRendererText.width-chars", 1]], [character])).minWidth.value, 22.5);
  assert.deepEqual(convert([["Label.width-chars", -1]], [character]), []);
  assert.match(reason(convert([["Label.max-width-chars", 10]], [character])), /the width that the parent gives/);
  // A short text needs less room than its limit before it loses its end.
  const cut = [["Label.max-width-chars", 10], ["Label.ellipsize", "end"]];
  assert.equal(styleOf(convert(cut, [character, ["Pango.Layout.unwrapped-width", 40]])).minWidth.value, 40);
});

test("a scrolled window follows its content only between its limits", () => {
  const content = ["ScrolledWindow.child-natural-size", { width: 500, height: 40 }];
  const height = (facts) => styleOf(convert(facts.map(([name, ...more]) => [`ScrolledWindow.${name}`, ...more]), [content])).height?.value;
  assert.equal(height([["propagate-natural-height", true]]), 40);
  assert.equal(height([["propagate-natural-height", true], ["min-content-height", 90, { unit: "dp" }]]), 90);
  assert.equal(height([["propagate-natural-height", true], ["max-content-height", 25]]), 25);
  assert.equal(height([["propagate-natural-height", false], ["max-content-height", 25]]), undefined);
});

test("a center box shrinks its middle first or last", () => {
  const children = { start: { least: 40, natural: 120 }, center: { least: 50, natural: 140 }, end: { least: 60, natural: 60 } };
  const widths = (isLast, room, own = children) => {
    const results = convert([["CenterBox.shrink-center-last", isLast]], [["CenterBox.children-widths", own], ["Widget.width", room]]);
    return results.length ? (reason(results) ?? ["start", "center", "end"].map((on) => styleOf(results, on).width.value)) : [];
  };
  assert.deepEqual(widths(true, 280), [80, 140, 60]);
  assert.deepEqual(widths(true, 220), [40, 120, 60]);
  assert.deepEqual(widths(false, 280), [120, 100, 60]);
  assert.deepEqual(widths(false, 220), [110, 50, 60]);
  assert.deepEqual(widths(true, 400), []);
  assert.match(widths(true, 280, { ...children, end: { least: 20, natural: 60 } }), /how the start and the end share/);
});

test("columns are as many as fit between the limits", () => {
  const columns = (facts, widths, room = 300) => {
    const results = convert(facts, [["Widget.width", room], ["FlowBox.children-natural-width", widths], ["GridView.items-natural-width", widths]]);
    return styleOf(results).gridTemplateColumns?.tracks.length ?? reason(results);
  };
  assert.equal(columns([["FlowBox.homogeneous", true]], [60, 90]), 3);
  assert.equal(columns([["FlowBox.homogeneous", true], ["FlowBox.column-spacing", 30, { unit: "dp" }]], [60, 90]), 2);
  assert.equal(columns([["GridView.min-columns", 4], ["GridView.max-columns", 2]], [100]), 4);
  assert.equal(columns([["GridView.max-columns", 9]], [20]), 9);
  assert.match(columns([["FlowBox.max-children-per-line", 3]], [60, 90]), /different widths/);
});

test("the declarations of a style sheet apply to the classes a widget has", () => {
  const sheet = ["CssProvider.rules", { ".card": [["color", [1, 2, 3, 255]]], ".wide": [["min-width", 200, { unit: "px" }]] }];
  const style = styleOf(convert([["Widget.css-classes", ["card", "wide", "unknown"]]], [sheet]));
  assert.deepEqual([style.color.value, style.minWidth.value], ["#010203ff", 200]);
  assert.match(reason(convert([["Widget.css-classes", ["card"]]])), /CssProvider\.rules/);
  assert.deepEqual(convert([["CssProvider.prefers-contrast", "GTK_INTERFACE_CONTRAST_NO_PREFERENCE"]], [sheet]), []);
  assert.match(reason(convert([["Settings.gtk-theme-name", "Cold"]], [["CssProvider.themes", {}]])), /no declarations for Cold/);
});

test("a symbolic icon gives its shape and the text gives its color", () => {
  const files = ["IconTheme.files", { mail: "mail.svg", "mail-symbolic": "mail-symbolic.svg" }];
  const icon = (facts) => styleOf(convert(facts, [files]), "icon");
  assert.equal(icon([["Gtk.-gtk-icon-style", "symbolic"], ["Image.icon-name", "mail"]]).background.value, "currentcolor");
  assert.equal(icon([["Gtk.-gtk-icon-style", "regular"], ["Image.icon-name", "mail-symbolic"]]).fillLayers.layers[0].paint.reference.path, "mail.svg");
  assert.match(reason(convert([["Gtk.-gtk-icon-source", { icon: "flag" }]], [files])), /no file for flag/);
});
