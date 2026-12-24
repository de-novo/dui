import assert from "node:assert/strict";
import test from "node:test";
import { spaced } from "./section-spacing.mjs";

const section = (args = {}, slots = {}) => ({ type: "section", arguments: args, slots });
const told = (sections, spacing) => spaced(sections, spacing).map(({ declares = [] }) => Object.fromEntries(declares));

test("the space of a list stands between its sections, half on each side when it is compact", () => {
  assert.deepEqual(told([section(), section(), section()], "ListSectionSpacing.compact"), [{ paddingBottom: 6 }, { paddingTop: 6, paddingBottom: 6 }, { paddingTop: 6 }]);
  assert.deepEqual(told([section(), section()], 20), [{ paddingBottom: 20 }, { paddingTop: 0 }]);
  assert.deepEqual(told([section(), section()]), [{}, {}]);
});

test("a section says its own space, and a title has none over it", () => {
  assert.deepEqual(told([section(), section({ listSectionSpacing: 8 })], "compact"), [{ paddingBottom: 8 }, { paddingTop: 0 }]);
  assert.deepEqual(told([section(), section({}, { title: ["Tea"] })], "compact"), [{ paddingBottom: 6 }, {}]);
});

test("the margins of a section are the edges they name", () => {
  assert.deepEqual(told([section({ listSectionMargins: { type: "SwiftUI.SectionMargins", arguments: { edges: "horizontal", length: 24 } } })]), [{ paddingStart: 24, paddingEnd: 24 }]);
  assert.deepEqual(told([section({ listSectionMargins: { type: "SwiftUI.SectionMargins", arguments: {} } })]), [{}]);
});
