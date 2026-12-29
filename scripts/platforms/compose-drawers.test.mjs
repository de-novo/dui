import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const text = (value) => ({ type: "Text", arguments: { text: value } });
const drawer = (type, state, { density = 2, scrimColor } = {}) =>
  controlTree({ platform: "compose", type, arguments: { drawerContent: { type: "ModalDrawerSheet", arguments: { content: [text("Mail")] } }, content: text("Inbox"), drawerState: { type: "DrawerState", arguments: state }, ...(scrimColor && { scrimColor }) }, environment: density ? { density } : {}, location }, convertElement);
const styleOf = (node) => Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, value.value]));
const tags = (node) => node.children.map(({ tag }) => tag);
const reasons = (node) => (node.unresolvedStyle ?? []).map(({ reason }) => reason);

test("a modal drawer on its way stands its offset away, with a part of its scrim", () => {
  const [, scrim, over] = drawer("ModalNavigationDrawer", { currentOffset: -180.4 }).children;
  assert.equal(styleOf(over.children[0]).marginStart, -90);
  // 32% of black, and three quarters of it.
  assert.equal(styleOf(scrim).background, "#0000003d");
  const own = drawer("ModalNavigationDrawer", { currentOffset: -360 }, { scrimColor: "#ff000080" });
  assert.equal(styleOf(own.children[1]).background, "#ff000040");
});

test("a drawer whose offset is that of a rest is at rest", () => {
  const rest = (word) => drawer("ModalNavigationDrawer", { currentValue: word });
  assert.deepEqual(drawer("ModalNavigationDrawer", { currentOffset: 0 }), rest("DrawerValue.Open"));
  assert.deepEqual(drawer("ModalNavigationDrawer", { currentOffset: -720 }), rest("DrawerValue.Closed"));
  assert.match(reasons(drawer("ModalNavigationDrawer", { currentOffset: 20 }))[0], /past its open place/);
  assert.match(reasons(drawer("ModalNavigationDrawer", { currentOffset: -20 }, { density: 0 }))[0], /do not include its density/);
});

test("the page beside a drawer that can be dismissed keeps its width", () => {
  const node = drawer("DismissibleNavigationDrawer", { currentOffset: -180 });
  assert.deepEqual(tags(node), ["drawer place", "drawer page"]);
  assert.deepEqual([styleOf(node.children[0]).marginStart, styleOf(node.children[1])], [-90, { width: 100, shrink: 0 }]);
  assert.deepEqual(tags(drawer("DismissibleNavigationDrawer", { currentValue: "DrawerValue.Closed" })), ["drawer page"]);
});
