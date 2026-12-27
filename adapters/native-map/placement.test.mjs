import assert from "node:assert/strict";
import test from "node:test";
import { siblingConstraint, marginsOf } from "./relative-layout.mjs";
import { composeRules } from "./compose-places.mjs";
import { gtkSizeRules } from "./gtk-sizes.mjs";
import { alignmentDimensions, withModelNames, withOwnConstraints } from "./auto-layout-tree.mjs";
import { framesOf } from "./compositional-frames.mjs";

const like = (path, value, more) => ({ path, value, ...more });

test("a relative margin with no direction leaves the physical edge open", () => {
  const read = (name) => name === "layout_marginStart" ? { value: 7, unit: "dp" } : undefined;
  assert.equal(marginsOf(read).left, undefined);
  assert.equal(marginsOf(read, "rtl").right, 7);
  const rules = [{ name: "layout_alignLeft", id: "a", margins: {} }];
  assert.equal(siblingConstraint(rules, read), undefined);
  assert.equal(siblingConstraint(rules, read, "rtl"), "left = #a.left, top = parent.top");
});

test("a tab centers its content and needs no lookup for a supplied position", () => {
  const value = { currentTabPosition: { left: 1.125, width: 53, contentWidth: 22 }, matchContentSize: true };
  const { gives } = composeRules.tabPlace({ rule: { gives: { width: "width", offset: "offset" } }, read: [{ value }], around: assert.fail, like });
  assert.equal(gives[0].value, 22);
  assert.deepEqual(gives[1].value.x, { value: 16.625, unit: "dp" });
});

test("a fixed column count needs no child measurements", () => {
  const rule = { limits: ["low", "high"], gives: "columns" };
  const { gives } = gtkSizeRules.fittingColumns({ rule, given: (key) => key === "columns" ? undefined : 3, near: assert.fail, around: assert.fail, like });
  assert.equal(gives[1].model.value.tracks.length, 3);
});

test("an alignment inset keeps the dimension constraint with its source", () => {
  const from = { file: "ui.swift" };
  const fact = { platform: "iOS", path: "UIKit.NSLayoutDimension.constraint(equalToConstant:)", value: { self: { item: "self", attribute: "height" } }, from };
  const inset = { platform: "iOS", path: "UIKit.UIView.alignmentRectInsets" };
  const [one, other] = alignmentDimensions([fact, inset]);
  assert.equal(one.path, "UIKit.UIView.constraints");
  assert.equal(one.from, from);
  assert.equal(other, inset);
});

test("a parent constraint follows its child into a slot, keeping its source", () => {
  const from = { line: 4 };
  const fact = { platform: "macOS", path: "AppKit.NSView.constraints", value: [{ args: { item: "#b", other: "self" } }], from };
  const root = withOwnConstraints({ facts: [fact], slots: { body: [{ id: "b" }] } });
  const [moved] = root.slots.body[0].facts;
  assert.equal(moved.from, from);
  assert.deepEqual(moved.value, [{ args: { item: "self", other: "superview" } }]);
  assert.deepEqual(root.facts, []);
});

test("a custom collection group requires its application's frames", () => {
  const dimension = { type: "absolute", arguments: { _: 18 } };
  const layoutSize = { arguments: { widthDimension: dimension, heightDimension: dimension } };
  const group = { type: "custom", arguments: { layoutSize } };
  const layout = { arguments: { section: { arguments: { group } } } };
  assert.throws(() => framesOf(layout, [1], { width: 72, height: 72 }), /application's own code/);
  group.arguments.itemProvider = [{ frame: [1.25, -1.25, 8.5, 12], zIndex: 5 }];
  const [item] = framesOf(layout, [1], { width: 72, height: 72 }).sections[0].items;
  assert.deepEqual(item.frame, { x: 1.5, y: -1, width: 8.5, height: 12 });
  assert.equal(item.z, 5);
});

test("constraint settings retain the winning argument, provenance and unknown facts", () => {
  const from = { text: "source constraint", location: { file: "view.swift" } };
  const pin = (id) => ({ platform: "iOS", path: "UIKit.NSLayoutAnchor.constraint(equalTo:constant:)", id, value: { c: { value: 2, unit: "dp" } }, from });
  const set = (of, value) => ({ platform: "iOS", path: "UIKit.NSLayoutConstraint.constant", of, value });
  const opaque = { value: 7, unit: "pt", record: undefined };
  const unmade = set("absent", 4);
  const unknown = { ...set("gap", 8), path: "UIKit.NSLayoutConstraint.notASetter" };
  const missing = set("undefined", 42);
  const input = {
    facts: [pin("gap"), pin("other"), pin(undefined), set("gap", 5), unmade, unknown, missing],
    slots: { controls: [{ facts: [set("other", opaque)] }] },
  };
  const { facts, slots } = withOwnConstraints(input);
  assert.deepEqual(facts[0].value.c, { value: 5, unit: "dp" });
  assert.equal(facts[0].from, from);
  assert.equal(facts[1].value.c, opaque);
  assert.deepEqual(facts[2].value.c, { value: 2, unit: "dp" });
  assert.deepEqual(facts.slice(3), [unmade, unknown, missing]);
  assert.deepEqual(slots.controls[0].facts, []);
  assert.equal(input.facts[0].value.c.value, 2);
  assert.equal(input.slots.controls[0].facts.length, 1);
});

test("model names leave unrelated declarations alone and record one reason per incomplete rule", () => {
  const from = { text: "anchor", line: 2 };
  const rule = (value, property = "edgeConstraint") => ({ property, value: { kind: "keyword", value }, from });
  const [ok, missing, other] = [rule("#title.top = #bar.bottom"), rule("#missing.start = #nope.end"), rule("#title", "color")];
  const element = { style: [ok, missing, other], unresolvedStyle: [{ reason: "earlier" }] };
  withModelNames([element], new Map([["title", "page.0"], ["bar", "page.1"]]));
  assert.equal(ok.value.value, "#page.0.top = #page.1.bottom");
  assert.equal(ok.from, from);
  assert.equal(other.value.value, "#title");
  assert.equal(missing.value.kind, "unresolved");
  assert.match(missing.value.reason, /missing and nope/);
  assert.deepEqual(element.unresolvedStyle, [{ reason: "earlier" }, { ...from, reason: missing.value.reason }]);
});
