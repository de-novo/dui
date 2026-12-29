import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "a.swift", line: 1, column: 1, start: 0, end: 1 };
const dp = (value) => ({ value, unit: "dp" });
const anchor = (item, name) => ({ value: { item, attribute: `${name}Anchor` } });
/** Names of UIKit, or of AppKit on macOS. */
const kitOf = (platform) => (platform === "macOS" ? "AppKit" : "UIKit");
const facts = (platform, list) =>
  list.map(([path, value, more]) => ({ platform, path: path.replace("KIT", kitOf(platform)), value, direction: "ltr", from: { syntax: "inline", text: "host", location }, ...more }));
const viewOf = (platform) => (id, list, children) => ({ type: platform === "macOS" ? "AppKit.NSView" : "UIKit.UIView", id, facts: facts(platform, list), ...(children ? { children } : {}) });

const pin = (item, own, to, at, c, id) => ["KIT.NSLayoutAnchor.constraint(equalTo:constant:)", { self: anchor(item, own), anchor: anchor(to, at), c: dp(c) }, id && { id }];
const length = (item, name, c, id) => ["KIT.NSLayoutDimension.constraint(equalToConstant:)", { self: anchor(item, name), c: dp(c) }, id && { id }];
const later = (member, value, of) => [`KIT.NSLayoutConstraint.${member}`, value, { of }];

/** The rules and the open reasons of every view inside a tree, by its place. */
function read(build, platform = "iOS") {
  const view = viewOf(platform);
  const root = controlTree({ ...build(view), platform: platform.toLowerCase(), location }, convertElement);
  const found = {};
  const walk = (node) => {
    const own = (node.style ?? []).find(({ property }) => property === "edgeConstraint")?.value;
    found[node.id] = { rules: own?.kind === "keyword" ? JSON.parse(own.value) : undefined, open: (node.unresolvedStyle ?? []).map(({ reason }) => reason) };
    for (const child of node.children ?? []) if (child.kind === "element") walk(child);
  };
  walk(root);
  return found;
}

for (const platform of ["iOS", "macOS"])
  test(`a constraint written on the view around goes to the view it moves (${platform})`, () => {
    const found = read((view) => view("page", [pin("#bar", "top", "#title", "bottom", 6), pin("#title", "leading", "self", "leading", 8)], [view("title", []), view("bar", [])]), platform);
    assert.equal(found["page.0"].rules, "start = parent.start + 8");
    assert.equal(found["page.1"].rules, "top = #page.0.bottom + 6");
    assert.deepEqual([found.page.rules, found.page.open], [undefined, []]);
  });

for (const platform of ["iOS", "macOS"])
  test(`what a source sets on a constraint later belongs to it (${platform})`, () => {
    const found = read((view) => view("page", [later("constant", 20, "height"), later("priority", 600, "height"), later("constant", 14, "gap")], [view("bar", [length("self", "height", 44, "height"), pin("self", "top", "superview", "top", 6, "gap")])]), platform);
    assert.deepEqual(found["page.0"].rules.split(", ").sort(), ["height = 20 @600", "top = parent.top + 14"]);
    assert.deepEqual(found.page.open, []);
  });

test("the last of several settings in one view holds", () => {
  const found = read((view) => view("page", [], [view("bar", [pin("self", "top", "superview", "top", 6, "gap"), later("constant", 10, "gap"), later("constant", 20, "gap")])]));
  assert.equal(found["page.0"].rules, "top = parent.top + 20");
});

test("a constraint that is switched off is no rule", () => {
  const found = read((view) => view("page", [later("isActive", false, "low")], [view("bar", [pin("self", "top", "superview", "top", 6), pin("self", "top", "superview", "top", 90, "low")])]));
  assert.equal(found["page.0"].rules, "top = parent.top + 6");
});

test("settings of two views without an order leave the constraint open", () => {
  const found = read((view) => view("page", [later("constant", 10, "gap")], [view("bar", [pin("self", "top", "superview", "top", 6, "gap"), later("constant", 20, "gap")])]));
  assert.equal(found["page.0"].rules, undefined);
  assert.match(found["page.0"].open.join(), /Several views set the same member/);
});

test("a constraint in a list is set by its name as well", () => {
  const [, args] = pin("#bar", "top", "self", "top", 6);
  const page = (...more) => read((view) => view("page", [["UIKit.UIView.addConstraints(_:)", { constraints: { value: [{ api: "UIKit.NSLayoutAnchor.constraint(equalTo:constant:)", args, id: "gap" }] } }], later("constant", 20, "gap")], [view("bar", more)]));
  assert.equal(page()["page.0"].rules, "top = parent.top + 20");
  const twice = page(later("constant", 30, "gap"))["page.0"];
  assert.equal(twice.rules, undefined);
  assert.match(twice.open.join(), /Several views set the same member/);
});

test("the spacing at the edge of a view is the one of its own toolkit", () => {
  const spaced = (platform) => read((view) => view("page", [["KIT.NSLayoutXAxisAnchor.constraint(equalToSystemSpacingAfter:multiplier:)", { self: anchor("#bar", "leading"), anchor: anchor("self", "leading"), multiplier: { value: 1 } }]], [view("bar", [])]), platform)["page.0"].rules;
  assert.deepEqual([spaced("iOS"), spaced("macOS")], ["start = parent.start + 8", "start = parent.start + 20"]);
});

test("a setting of a constraint that nobody makes is reported", () => {
  const found = read((view) => view("page", [], [view("bar", [later("constant", 20, "unknown")])]));
  assert.equal(found["page.0"].open.length, 1);
});

test("a name that is not beside the view leaves the rule open", () => {
  const found = read((view) => view("page", [], [view("bar", [pin("self", "top", "#title", "bottom", 6)]), view("group", [], [view("title", [])])]));
  assert.equal(found["page.0"].rules, undefined);
  assert.match(found["page.0"].open.join(), /title, which is no view beside this one/);
});

test("the recorded model of a tree is the one that the reader gives today", () => {
  const { tree, model } = JSON.parse(readFileSync(new URL("../../fixtures/native-constraints/tree.json", import.meta.url), "utf8"));
  assert.deepEqual(JSON.parse(JSON.stringify(controlTree(tree, convertElement))), model);
});

for (const platform of ["macOS", "iOS"]) {
  const kit = kitOf(platform);
  const view = platform === "macOS" ? "NSView" : "UIView";
  const edges = ["KIT." + view + ".alignmentRectInsets", { top: dp(4), left: dp(6), bottom: dp(2), right: dp(8) }];
  const size = ["width", "height"].map((side, i) => ["KIT.NSLayoutDimension.constraint(equalToConstant:)", { self: { value: side + "Anchor" }, c: dp(i ? 64 : 96) }]);
  const declarations = (list) => {
    const result = convertElement(facts(platform, list));
    assert.deepEqual(result.unresolvedStyle, []);
    return Object.fromEntries(result.style.map(({ property, value }) => [property, value.value]));
  };
  test(kit + " dimensions constrain the alignment rectangle in both readers", () => {
    const actual = declarations([...size, edges]);
    assert.equal(actual.edgeConstraint, '"width = 96, height = 64"');
    assert.equal(actual.width, undefined);
    assert.equal(actual.height, undefined);
    assert.deepEqual(declarations([edges, ...size]), actual);
    const page = read((make) => make("page", [], [make("bar", [edges, ...size])]), platform);
    assert.equal(page["page.0"].rules, JSON.parse(actual.edgeConstraint));
    const rtl = declarations([edges, ...size].map(([path, args]) => [path, args, { direction: "rtl" }]));
    assert.deepEqual([rtl.opticalInsetStart, rtl.opticalInsetEnd], [8, 6]);
    assert.equal(rtl.edgeConstraint, actual.edgeConstraint);
  });
  test(kit + " physical frame dimensions and unrelated targets stay independent", () => {
    const frame = ["KIT." + view + ".frame", { x: dp(32), y: dp(40), width: dp(96), height: dp(64) }, { yAxis: "down" }];
    for (const list of [[frame, edges], size, [...size, [...edges, { on: "icon" }]]]) {
      const actual = declarations(list);
      assert.deepEqual([actual.width, actual.height, actual.edgeConstraint], [96, 64, undefined]);
    }
  });
}

for (const platform of ["iOS", "macOS"]) {
  test(`${platform} constraint identifiers are names even if they match object properties`, () => {
    const found = read((view) => view("page", [later("constant", 19, "__proto__"), later("priority", 740, "constructor")], [
      view("bar", [pin("self", "top", "superview", "top", 4, "__proto__"), length("self", "height", 30, "constructor")]),
    ]), platform);
    assert.deepEqual(found["page.0"].rules.split(", ").sort(), ["height = 30 @740", "top = parent.top + 19"]);
    assert.deepEqual(found.page.open, []);
  });

  test(`${platform} separate views may repeat one setting and supply different members`, () => {
    const found = read((view) => view("page", [later("constant", 5, "gap"), later("constant", 12, "gap")], [
      view("bar", [pin("self", "top", "superview", "top", 4, "gap"), later("constant", 12, "gap")]),
      view("sibling", [later("priority", 750, "gap")]),
    ]), platform);
    assert.equal(found["page.0"].rules, "top = parent.top + 12 @750");
    for (const item of Object.values(found)) assert.deepEqual(item.open, []);
  });
}
