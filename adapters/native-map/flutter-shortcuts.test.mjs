import assert from "node:assert/strict";
import { test } from "node:test";
import { shortcutText } from "./flutter-shortcuts.mjs";
import { speakerAt } from "./local-words.mjs";

const single = (key, held = {}) => ({ type: "widgets.SingleActivator", arguments: { trigger: `LogicalKeyboardKey.${key}`, ...held } });
const text = (activator, environment) => shortcutText(activator, speakerAt(environment));

test("a menu writes the names of the keys in the order of the platform", () => {
  const held = { shift: true, control: true, alt: true, meta: true };
  assert.equal(text(single("keyS", held)), "Alt+Ctrl+Meta+Shift+S");
  assert.equal(text(single("keyS", held), { targetPlatform: "windows" }), "Alt+Ctrl+Win+Shift+S");
  assert.equal(text(single("keyS", held), { targetPlatform: "macos" }), "⌃ ⌥ ⇧ ⌘ S");
  assert.equal(text(single("delete", { control: true }), { locale: "de" }), "Strg+Entf");
});

test("arrows, digits and marks are the signs that they write", () => {
  assert.deepEqual(["arrowLeft", "enter", "digit7", "comma", "f5"].map((key) => text(single(key))), ["←", "↵", "7", ",", "F5"]);
});

test("a character has its shift key in itself", () => {
  assert.equal(text({ type: "widgets.CharacterActivator", arguments: { character: "?", control: true, shift: true } }), "Ctrl+?");
});

test("a key without a known name stays open", () => {
  assert.equal(text(single("launchMail")), undefined);
  assert.equal(shortcutText({ type: "LogicalKeySet" }, speakerAt()), undefined);
});
