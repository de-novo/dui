import assert from "node:assert/strict";
import test from "node:test";
import surroundings from "../../rules/input/native-surroundings.v1.json" with { type: "json" };
import { changeRules, contentRules } from "./content.mts";
import { controlTree } from "./controls.mjs";
import { ACTIONS } from "./content-actions.mjs";
import { withSelected } from "./content-facts.mjs";
import { calendarParts } from "./calendar-values.mjs";
import { withStateBlocks } from "./state-blocks.mjs";
import { withImpliedParts } from "./route-bars.mjs";
import { directionRules } from "./own-direction.mjs";
import { pagesInSidebar } from "./tab-customization.mjs";

test("a state callback decides before the key and still visits the nested facts in place", () => {
  const table = surroundings.platforms.Compose.states;
  const path = Object.keys(table.blocks).find((key) => table.blocks[key].byKey);
  const from = { line: 1 };
  const block = (active) => ({ platform: "Compose", path, from, value: { active, facts: [{ path: "item", value: 0 }] } });
  const calls = [];
  const out = withStateBlocks([block({ result: false }), block({ result: true }), block(undefined)], [], (platform) => {
    calls.push(platform);
    return table;
  });
  assert.deepEqual(calls, Array(4).fill("Compose"));
  assert.equal(out[0].value, 0);
  assert.equal(out[0].from, from);
  assert.match(out[1].problem, /key of the state/);
  assert.equal(out[1].from, from);
});

test("an unchosen segment still wraps its original content and looks up the kind before selection", () => {
  const item = { type: "Title" };
  const calls = [];
  const select = { rule: { item: "segment" }, is: (one) => { calls.push(one); return false; } };
  const [out] = withSelected([item], select, () => { calls.push("kind"); return "label"; });
  assert.deepEqual(calls, ["kind", item]);
  assert.equal(out.content[0], item);
  assert.deepEqual(out.control, { kind: "segment" });
});

test("a control enumerates slots in UTF-16 order and keeps invalid row locations", () => {
  const location = { file: "root", line: 1 };
  const row = { file: "row", line: 8 };
  const root = { platform: "gtk", type: "ExampleWidget", location, control: { kind: "text-field" },
    slots: { text: [""], "\ue000": ["after"], "🌍": ["before"] }, invalidRowLocations: [row], unread: ["x"] };
  const tree = controlTree(root, assert.fail);
  assert.deepEqual(Object.keys(tree.control.slots), ["🌍", "\ue000"]);
  assert.deepEqual(tree.unresolvedStyle[0].location, row);
  assert.equal(tree.unresolvedStyle[1].location, tree.location);
  assert.match(tree.unresolvedStyle[1].reason, /What x does/);
});

test("calendar fields preserve missing, null, zero and the identity of dates", () => {
  const date = new Date(0);
  date.self = date;
  const range = calendarParts("range", [date]);
  assert.equal(range.selected, date);
  assert.ok(Object.hasOwn(range, "end"));
  assert.equal(range.end, undefined);
  assert.deepEqual(calendarParts("time", { arguments: { hour: 0, minute: null } }), { hour: 0, minute: 0 });
  assert.deepEqual(calendarParts("limits", false), { first: null });
  assert.deepEqual(calendarParts("selected", []), { selected: null, others: [] });
});

test("a dialog speaks once and a supplied leading widget suppresses that request", () => {
  const rules = changeRules("flutter").routeBars;
  const type = "cupertino.CupertinoNavigationBar";
  const calls = [];
  const title = { type: "Title" };
  title.self = title;
  const route = { isDialog: true, canPop: true, isPage: true, isTitled: true, title };
  const node = { type, environment: { route }, speaker: { say: (word) => { calls.push(word); return "Cancel"; } } };
  const out = withImpliedParts(rules, node, (name) => name);
  assert.equal(out.arguments.middle, title);
  assert.equal(out.arguments.leading.arguments.child, "Cancel");
  const own = withImpliedParts(rules, { ...node, arguments: { leading: title } }, (name) => name);
  assert.equal(own.arguments.leading, title);
  assert.deepEqual(calls, [rules.bars[type].cancel.word]);
});

test("sidebar preferences override the default and an unknown visibility stays unresolved", () => {
  const rule = contentRules("ios", "SwiftUI.TabView").exact.content;
  const page = { type: rule.type, arguments: { defaultVisibility: "hidden", customizationID: "item" } };
  const shown = (visibility) => pagesInSidebar([page], { tabViewCustomization: { arguments: { sidebarVisibility: { item: visibility } } } }, rule);
  assert.equal(shown("visible")[0], page);
  assert.deepEqual(shown("hidden"), []);
  assert.equal(shown("bad"), undefined);
});

test("a custom accessory with unknown placement leaves both sides untouched", () => {
  const found = { slots: {} };
  const rule = { accessories: { leading: ["first"], trailing: ["last"] } };
  const placement = { type: "leading", arguments: { at: "callback" } };
  const configuration = { type: "Configuration", arguments: { placement } };
  const items = [{ type: "first" }, { type: "customView", arguments: { configuration } }];
  assert.equal(ACTIONS.accessories(found, items, { rule }), false);
  assert.deepEqual(found.slots, {});
});

test("physical sides bind direction lazily and keep the SDK member", () => {
  const calls = [];
  const member = { value: 3, unit: "dp" };
  const { change } = directionRules.ownSides({ rule: { physical: true }, given: (key) => { calls.push(key); return "rtl"; } });
  assert.deepEqual(calls, []);
  const fact = change({ path: "r", value: { "bottomEnd.y": member } });
  assert.equal(fact.value["bottomLeft.y"], member);
  assert.deepEqual(calls, ["textDirection"]);
});

test("unselected values need no control or node lookup", () => {
  const item = { get control() { return assert.fail("unexpected control lookup"); } };
  const items = [null, undefined, item];
  const selected = withSelected(items, { rule: {}, is: () => false }, assert.fail);
  assert.equal(selected[0], null);
  assert.equal(selected[1], undefined);
  assert.equal(selected[2], item);
});
