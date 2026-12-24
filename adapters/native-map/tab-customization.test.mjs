// Which tabs a customization takes out of the sidebar.
import assert from "node:assert/strict";
import { test } from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "Tabs.swift", line: 1, column: 1 };
const n = (type, given = {}) => ({ type, arguments: given });
const tab = (title) => n("SwiftUI.Tab", { _: title, customizationID: title, content: n("SwiftUICore.Text", { _: `page ${title}` }) });
const TABS = [tab("Mail"), n("SwiftUI.TabSection", { _: "More", content: [tab("Notes"), tab("Trash")] })];
const view = (tabViewCustomization, more) => controlTree({ platform: "macos", location, ...n("SwiftUI.TabView", { content: TABS, tabViewStyle: "sidebarAdaptable", tabViewCustomization, ...more }) }, () => ({}));
const hidden = (...ids) => n("SwiftUI.TabViewCustomization", { sidebarVisibility: Object.fromEntries(ids.map((id) => [id, ".hidden"])) });
const words = (node) => (node.kind === "text" ? [node.parts[0].value] : (node.children ?? []).flatMap(words));
const rows = (tree) => words(tree).filter((word) => !word.startsWith("page"));

test("a hidden tab has no row, also in a section", () => {
  assert.deepEqual(rows(view(hidden())), ["Mail", "More", "Notes", "Trash"]);
  assert.deepEqual(rows(view(hidden("Notes"))), ["Mail", "More", "Trash"]);
});

test("a tab that the application leaves out has a row once a person shows it", () => {
  const more = { content: [tab("Mail"), { ...tab("Notes"), modifiers: [{ name: "defaultVisibility", arguments: { _: ".hidden", for: ".sidebar" } }] }] };
  const shown = n("SwiftUI.TabViewCustomization", { sidebarVisibility: { Notes: ".visible" } });
  assert.deepEqual(rows(view(undefined, more)), ["Mail"]);
  assert.deepEqual(rows(view(shown, more)), ["Mail", "Notes"]);
});

test("the bar of tabs keeps every tab", () => {
  const pages = { content: [tab("Mail"), tab("Notes")], tabViewStyle: undefined };
  assert.deepEqual(rows(view(hidden("Notes"), pages)), ["Mail", "Notes"]);
});

test("a change that is not known is reported, and every tab stays", () => {
  const tree = view(n("SwiftUI.TabViewCustomization", { sectionOrder: ["More"] }));
  assert.deepEqual(rows(tree), ["Mail", "More", "Notes", "Trash"]);
  assert.match(tree.unresolvedStyle[0].reason, /tabViewCustomization/);
});
