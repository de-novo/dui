import assert from "node:assert/strict";
import { test } from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app.dart", start: 0, end: 0, line: 1, column: 1 };
const item = (label) => ({ type: "widgets.BottomNavigationBarItem", arguments: { label } });
const items = (count) => ["One", "Two", "Three", "Four", "Five"].slice(0, count).map(item);
const tree = (type, given, environment) =>
  controlTree({ platform: "flutter", type, arguments: given, environment, location }, () => ({}));
const bar = (count, given = {}, environment) =>
  tree(
    "material.BottomNavigationBar",
    { items: items(count), currentIndex: 0, ...given },
    environment,
  );
const reasons = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);

test("a bar of four items shifts and hides the other texts, unless the app says otherwise", () => {
  assert.equal(bar(3).control.numbers, undefined);
  assert.deepEqual(bar(4).control.numbers, { shifting: 1, "without-other-labels": 1 });
  assert.equal(bar(4, { type: "BottomNavigationBarType.fixed" }).control.numbers, undefined);
  assert.deepEqual(bar(4, { showUnselectedLabels: true }).control.numbers, { shifting: 1 });
  assert.deepEqual(bar(3, { showUnselectedLabels: false }).control.numbers, {
    "without-other-labels": 1,
  });
});

test("a layout for a window on its side needs to know how the window lies", () => {
  const lying = { orientation: "landscape", windowHeight: 400 };
  const numbers = (layout, environment) =>
    bar(3, { landscapeLayout: `BottomNavigationBarLandscapeLayout.${layout}` }, environment).control
      .numbers;
  assert.deepEqual(numbers("centered", lying), { widest: 400 });
  assert.deepEqual(numbers("linear", lying), { "in-line": 1 });
  assert.equal(numbers("spread", lying), undefined);
  assert.equal(numbers("linear", { orientation: "portrait" }), undefined);
  const open = bar(3, { landscapeLayout: "BottomNavigationBarLandscapeLayout.linear" });
  assert.deepEqual(reasons(open), [
    "The argument landscapeLayout of material.BottomNavigationBar is not a known part of the control",
  ]);
  assert.equal(
    reasons(
      bar(
        3,
        { landscapeLayout: "BottomNavigationBarLandscapeLayout.centered" },
        { orientation: "landscape" },
      ),
    ).length,
    1,
  );
});

test("an item takes the look and the kind of the bar it stands in", () => {
  const inside = (type) => tree(type, { items: items(1), currentIndex: 0 }).children[0].control;
  assert.deepEqual(inside("cupertino.CupertinoTabBar"), {
    look: "cupertino",
    kind: "tab-bar-item",
    state: ["selected"],
    slots: { label: ["root.0.0"] },
  });
  assert.deepEqual(inside("material.BottomNavigationBar"), {
    look: "flutter",
    kind: "classic-tab-bar-item",
    state: ["selected"],
    slots: { label: ["root.0.0"] },
  });
});
