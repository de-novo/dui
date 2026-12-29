import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = { syntax: "inline", text: "host", location: { file: "a.swift", line: 1, column: 1, start: 0, end: 1 } };
const dp = (value) => ({ value, unit: "dp" });
const at = (item, attribute, more = {}) => ({ value: { item, attribute, ...more } });
const call = (relation, value) => {
  const size = Object.hasOwn(value, "m");
  const names = [relation, ...(size ? ["multiplier"] : []), ...(Object.hasOwn(value, "c") ? ["constant"] : [])];
  return [`UIKit.${size ? "NSLayoutDimension" : "NSLayoutAnchor"}.constraint(${names.join(":")}:)`, value];
};
const MADE = "UIKit.NSLayoutConstraint.init(item:attribute:relatedBy:toItem:attribute:multiplier:constant:)";
const made = (view1, attr1, relation, view2, attr2, multiplier, c, more = {}) => [
  MADE,
  { view1: { value: view1 }, attr1: { value: attr1 }, relation: { value: relation }, view2: { value: view2 }, attr2: { value: attr2 }, multiplier: { value: multiplier }, c: dp(c), ...more },
];
const converted = (facts, { direction = "ltr", platform = "iOS", owner } = {}) =>
  convertElement(facts.map(([path, value]) => ({ platform, path, value, direction, owner, from })));
const text = (facts, more) => converted(facts, more).style.find(({ property }) => property === "edgeConstraint")?.value.value;

test("the constraints of a view become one list of rules", () => {
  const facts = [
    call("equalTo", { self: { value: "leadingAnchor" }, anchor: at("superview", "leadingAnchor"), c: dp(12) }),
    call("lessThanOrEqualTo", { self: { value: "trailingAnchor" }, anchor: at("#price", "leadingAnchor"), c: dp(-8) }),
    call("equalTo", { self: { value: "centerYAnchor" }, anchor: at("superview", "centerYAnchor") }),
  ];
  assert.equal(text(facts), '"start = parent.start + 12, end <= #price.start - 8, center-y = parent.center-y"');
});

test("a size follows a factor of another size, its own included", () => {
  const half = call("equalTo", { self: { value: "widthAnchor" }, anchor: at("superview", "widthAnchor"), m: { value: 0.5 }, c: dp(-4) });
  const ratio = call("equalTo", { self: { value: "heightAnchor" }, anchor: at("self", "widthAnchor"), m: { value: 0.75 } });
  assert.equal(text([half, ratio]), '"width = parent.width * 0.5 - 4, height = self.width * 0.75"');
});

test("a constraint that names the view second says the same of it", () => {
  assert.equal(text([made("superview", "trailing", "equal", "self", "trailing", 1, 8)]), '"end = parent.end - 8"');
  assert.equal(text([made("superview", "bottom", "greaterThanOrEqual", "self", "bottom", 1, 8)]), '"bottom <= parent.bottom - 8"');
  assert.equal(text([made("#a", "width", "lessThanOrEqual", "self", "width", 2, 10)]), '"width >= #a.width * 0.5 - 5"');
});

test("a priority below required follows the rule, by its number or its name", () => {
  assert.equal(text([made("self", "width", "equal", null, "notAnAttribute", 1, 90, { priority: { value: 600 } })]), '"width = 90 @600"');
  assert.equal(text([made("self", "top", "equal", "superview", "top", 1, 0, { priority: { value: "defaultHigh" } })]), '"top = parent.top @750"');
});

test("a guide takes its insets off the box of its view", () => {
  const insets = { top: dp(20), left: dp(4), bottom: dp(10), right: dp(8) };
  const guided = (attribute) => call("equalTo", { self: { value: attribute }, anchor: at("superview", attribute, { guide: "safeAreaLayoutGuide", insets }) });
  assert.equal(text([guided("leadingAnchor"), guided("bottomAnchor")]), '"start = parent.start + 4, bottom = parent.bottom - 10"');
  assert.equal(text([guided("leadingAnchor")], { direction: "rtl" }), '"start = parent.start + 8"');
  assert.equal(text([guided("centerXAnchor"), guided("widthAnchor")]), '"center-x = parent.center-x - 2, width = parent.width - 12"');
});

test("what is not known leaves the place open", () => {
  for (const fact of [
    call("equalTo", { self: { value: "topAnchor" }, anchor: { value: null } }),
    call("equalTo", { self: { value: "topAnchor" }, anchor: at("superview", "topAnchor", { guide: "layoutMarginsGuide" }) }),
    made("#a", "top", "equal", "#b", "top", 1, 0),
  ]) {
    const result = converted([fact]);
    assert.equal(result.style.length, 0);
    assert.match(result.unresolvedStyle[0].reason, /other view of a constraint/);
  }
});

test("AppKit writes the same constraints", () => {
  const fact = made("self", "leading", "equal", "superview", "leading", 1, 6);
  assert.equal(text([[fact[0].replace("UIKit", "AppKit"), fact[1]]], { platform: "macOS" }), '"start = parent.start + 6"');
});

test("the system spacing is 8 points, and 20 from the edge of a superview on the Mac", () => {
  const spaced = (item) => [
    "NSLayoutXAxisAnchor.constraint(equalToSystemSpacingAfter:multiplier:)",
    { self: { value: "leadingAnchor" }, anchor: at(item, item === "superview" ? "leadingAnchor" : "trailingAnchor"), multiplier: { value: 2 } },
  ];
  const on = (kit, item) => spaced(item).map((part, index) => (index ? part : `${kit}.${part}`));
  assert.equal(text([on("UIKit", "superview")]), '"start = parent.start + 16"');
  assert.equal(text([on("UIKit", "#a")]), '"start = #a.end + 16"');
  const between = ["UIKit.NSLayoutYAxisAnchor.constraint(equalToSystemSpacingBelow:multiplier:)", { self: { value: "firstBaselineAnchor" }, anchor: at("#a", "lastBaselineAnchor"), multiplier: { value: 1 } }];
  assert.equal(converted([between]).unresolvedStyle.length, 1);
});

test("a control keeps to its size as its class does, unless the source says otherwise", () => {
  const top = call("equalTo", { self: { value: "topAnchor" }, anchor: at("superview", "topAnchor") });
  const loose = ["UIKit.UIView.setContentHuggingPriority(_:for:)", { priority: { value: "defaultLow" }, axis: { value: "horizontal" } }];
  const kept = (facts, owner) => Object.fromEntries(converted(facts, { owner }).style.filter(({ property }) => property.startsWith("content")).map(({ property, value }) => [property, value.value]));
  assert.deepEqual(kept([top], "UIView"), {});
  assert.deepEqual(kept([top], "UISwitch"), { contentHuggingX: 750, contentHuggingY: 750 });
  assert.deepEqual(kept([loose, top], "UISwitch"), { contentHuggingX: 250, contentHuggingY: 750 });
  assert.deepEqual(kept([top, loose], "UISwitch"), { contentHuggingX: 250, contentHuggingY: 750 });
});
