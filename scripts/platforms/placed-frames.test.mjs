import assert from "node:assert/strict";
import test from "node:test";
import { withOwnConstraints } from "../../adapters/native-map/auto-layout-tree.mjs";
import { convertElement } from "./convert.mjs";

const from = { syntax: "inline", text: "host", location: { file: "a.swift", line: 1, column: 1, start: 0, end: 1 } };
const dp = (value) => ({ value, unit: "dp" });
const api = (name, args) => ({ api: name, ...(args ? { args } : {}) });
const converted = (facts, more = {}) => convertElement(facts.map(([path, value, own]) => ({ platform: "iOS", path, value, direction: "ltr", ...more, ...own, from })));
const named = ({ style }) => Object.fromEntries(style.map(({ property, value }) => [property, value.value]));
const rules = (...given) => named(converted(...given)).edgeConstraint;
const frame = (x, y, width, height) => ({ x: dp(x), y: dp(y), width: dp(width), height: dp(height) });

/** The length of `rule` in a superview of this size, such as `left = parent.width * 0.5 - 10`. */
function solved(text, size) {
  return Object.fromEntries(
    text.slice(1, -1).split(", ").map((one) => {
      const [, name, side, factor = 1, sign, rest = 0] = /^(\w+) = (?:parent\.(\w+)(?: \* (-?[\d.]+))?)?(?: ?([+-]) )?([\d.-]+)?$/.exec(one);
      return [name, (side ? size[side] * factor : 0) + (sign === "-" ? -1 : 1) * rest];
    }),
  );
}

test("an autoresizing mask shares the growth as UIKit does", () => {
  // The start and width that UIKit 26 gives in a superview that grows from 100 to 200 points.
  const measured = [
    [[], 20, 30, [20, 30]],
    [["flexibleWidth"], 20, 30, [20, 130]],
    [["flexibleLeftMargin"], 20, 30, [120, 30]],
    [["flexibleLeftMargin", "flexibleRightMargin"], 20, 30, [48.5, 30]],
    [["flexibleLeftMargin", "flexibleWidth", "flexibleRightMargin"], 20, 30, [40, 60]],
  ];
  for (const [mask, x, width, expected] of measured) {
    const style = named(converted([["UIKit.UIView.frame", frame(x, 0, width, 10)], ["UIKit.UIView.autoresizingMask", mask.map((name) => api(`UIKit.UIView.AutoresizingMask.${name}`)), { container: { width: 100, height: 10 } }]]));
    const { left, width: wide } = solved(style.edgeConstraint, { width: 200, height: 10 });
    // UIKit rounds down to the half points of its screen.
    for (const [at, own] of [left, wide].entries()) assert.ok(own - expected[at] >= -1e-3 && own - expected[at] < 0.5, `${mask} ${x} ${width}: ${own}`);
    assert.equal(style.width, undefined, "the frame is in the rules");
  }
});

test("a view at the start edge between two flexible margins stays open", () => {
  // UIKit moves it to the end edge when the superview changes its width, and only then.
  const result = converted([["UIKit.UIView.frame", frame(0, 0, 40, 10)], ["UIKit.UIView.autoresizingMask", ["flexibleLeftMargin", "flexibleRightMargin"], { container: { width: 100, height: 10 } }]]);
  assert.equal(result.unresolvedStyle.length, 1);
  assert.equal(named(result).left, 0);
});

test("a mask of AppKit counts from the bottom unless the superview is flipped", () => {
  const facts = [["AppKit.NSView.frame", frame(0, 10, 20, 30)], ["AppKit.NSView.autoresizingMask", ["minYMargin"]]];
  const place = (yAxis) => solved(rules(facts, { platform: "macOS", yAxis, container: { width: 100, height: 100 } }), { width: 100, height: 200 }).top;
  assert.deepEqual([place("up"), place("down")], [60, 110]);
  assert.match(converted(facts, { platform: "macOS", container: { width: 100, height: 100 } }).unresolvedStyle[0].reason, /./);
});

test("a mask without the size of the superview stays open and keeps the frame", () => {
  const result = converted([["UIKit.UIView.frame", frame(1, 2, 3, 4)], ["UIKit.UIView.autoresizingMask", ["flexibleWidth"]]]);
  assert.equal(named(result).width, 3);
  assert.equal(result.unresolvedStyle.length, 1);
});

test("the constraints of a layer point up, and keep what they leave out from the frame", () => {
  const made = (attribute, sourceName, sourceAttribute, more = {}) => api(`QuartzCore.CAConstraint.init(attribute:relativeTo:attribute:${more.m ? "scale:" : ""}${more.c ? "offset:" : ""})`, { attr: { value: api(`QuartzCore.CAConstraintAttribute.${attribute}`) }, srcId: { value: sourceName }, srcAttr: { value: api(`QuartzCore.CAConstraintAttribute.${sourceAttribute}`) }, ...more });
  const list = [made("minX", "superlayer", "minX", { c: dp(5) }), made("maxY", "superlayer", "maxY", { c: dp(-4) }), made("width", "superlayer", "width", { m: { value: 0.5 }, c: dp(-10) })];
  const facts = [["QuartzCore.CALayer.frame", frame(1, 2, 30, 20)], ["QuartzCore.CALayer.constraints", list]];
  assert.equal(rules(facts, { platform: "macOS", yAxis: "up" }), '"left = parent.left + 5, top = parent.top + 4, width = parent.width * 0.5 - 10, height = 20"');
});

const VFL = "UIKit.NSLayoutConstraint.constraints(withVisualFormat:options:metrics:views:)";
const format = (text, views, opts = []) => [VFL, { format: { value: text }, opts: { value: opts }, metrics: { value: { gap: 7 } }, views: { value: views } }];

test("a visual format gives each view its own constraints", () => {
  assert.equal(rules([format("H:|-12-[a(80)]-[b(>=50@700)]", { a: "self", b: "#b" })]), '"start = parent.start + 12, width = 80"');
  assert.equal(rules([format("H:|-12-[a(80)]-[b(>=50@700)]", { a: "#a", b: "self" })]), '"start = #a.end + 8, width >= 50 @700"');
  assert.equal(rules([format("V:[a]-gap-[b(a)]", { a: "#a", b: "self" }, [api("UIKit.NSLayoutConstraint.FormatOptions.alignAllLeading")])]), '"top = #a.bottom + 7, height = #a.height"');
  // The space before the edge of a superview is its margin, which the source has to know.
  assert.equal(converted([format("H:|-[a]", { a: "self" })]).unresolvedStyle.length, 1);
});

test("a constraint that is a value names its anchors", () => {
  const anchor = (owner, name, item) => ({ value: api(`UIKit.${owner}.${name}Anchor`, { self: { value: item } }) });
  const insets = { top: dp(20), left: dp(0), bottom: dp(10), right: dp(0) };
  const list = [
    api("UIKit.NSLayoutAnchor.constraint(equalTo:constant:)", { self: anchor("UIView", "top", "self"), anchor: anchor("UILayoutGuide", "top", { item: "superview", guide: "safeAreaLayoutGuide", insets }), c: dp(6) }),
    api("UIKit.NSLayoutDimension.constraint(equalToConstant:)", { self: anchor("UIView", "height", "self"), c: dp(44) }),
    api("UIKit.NSLayoutAnchor.constraint(equalTo:)", { self: anchor("UIView", "top", "#other"), anchor: anchor("UIView", "bottom", "self") }),
  ];
  assert.equal(rules([["UIKit.UIView.addConstraints(_:)", { constraints: { value: list } }]]), '"top = parent.top + 26, height = 44"');
});

test("constraints that keep a view from the edges of a keyboard", () => {
  const value = (edge) => ({ trackingConstraints: { value: [api("UIKit.NSLayoutConstraint.init(item:attribute:relatedBy:toItem:attribute:multiplier:constant:)", { view1: { value: "self" }, attr1: { value: "bottom" }, relation: { value: "equal" }, view2: { value: "superview" }, attr2: { value: "bottom" }, multiplier: { value: 1 }, c: dp(-9) })] }, edge: { value: edge } });
  const near = "UIKit.UITrackingLayoutGuide.setConstraints(_:activeWhenNearEdge:)";
  assert.equal(rules([[near, value("bottom")]]), '"bottom = parent.bottom - 9"');
  assert.equal(rules([[near, value("top")]]), undefined);
  assert.equal(rules([[near.replace("NearEdge", "AwayFrom"), value("top")]]), '"bottom = parent.bottom - 9"');
});

test("the constraints on a parent stand on the children that they move", () => {
  const tree = withOwnConstraints({
    id: "box",
    facts: [{ platform: "iOS", path: VFL, value: format("H:|-4-[a]-[b(20)]|", { a: "#a", b: "#b" })[1] }],
    children: [{ id: "a", facts: [] }, { id: "b" }, { id: "c" }],
  });
  const own = tree.children.map(({ facts }) => rules(facts.map(({ path, value }) => [path, value])));
  assert.deepEqual(own, ['"start = parent.start + 4"', '"start = #a.end + 8, end = parent.end, width = 20"', undefined]);
  // The parent itself is moved by none of them, so it keeps its own frame.
  assert.equal(named(converted([["UIKit.UIView.frame", frame(1, 2, 3, 4)], ...tree.facts.map(({ path, value }) => [path, value])])).width, 3);
});
