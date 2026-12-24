import assert from "node:assert/strict";
import test from "node:test";
import { tabs } from "./tab-pages.mjs";

const page = (title, place) => ({ type: "Page", arguments: { title, content: `${title} content`, ...(place ? { place: `Placement.${place}` } : {}) } });
const rule = { type: "Page", selected: "chosen", by: ["title"], top: { when: { width: "regular" }, place: "place", hidden: ["sidebarOnly"], opens: { mode: "sidebar" } } };
const read = (given) => {
  const found = { slots: {} };
  tabs(found, [page("One", "pinned"), page("Two", "sidebarOnly"), page("Three")], { rule, given });
  return found.slots;
};
const entries = ([bar]) => bar.content.map(({ control, arguments: { title, isSelected } }) => [title, control?.variant, isSelected]);

test("a wide window has the bar at the top, with the pinned tab at its end and none for the sidebar alone", () => {
  const slots = read({ width: "regular", chosen: "Three", mode: "sidebar" });
  assert.equal(slots["tab-bar"], undefined);
  assert.deepEqual(entries(slots["top-tabs"]), [["Three", undefined, true], ["One", "pinned", undefined]]);
  assert.deepEqual(slots["top-tabs"][0].control.numbers, { "top-tabs": 1, "sidebar-button": 1 });
  assert.deepEqual(slots.content, ["Three content"]);
  assert.deepEqual(read({ width: "regular" })["top-tabs"][0].control.numbers, { "top-tabs": 1 });
});

test("a narrow window has the bar at the bottom with every tab in its order", () => {
  const slots = read({ width: "compact" });
  assert.equal(slots["top-tabs"], undefined);
  assert.deepEqual(entries(slots["tab-bar"]).map(([title, variant]) => [title, variant]), [["One", undefined], ["Two", undefined], ["Three", undefined]]);
});
