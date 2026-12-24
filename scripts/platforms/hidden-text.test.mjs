// A password field shows signs in place of its text, in every look.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import test from "node:test";
import { controlTree } from "../../adapters/native-map/controls.mjs";

const folder = new URL("../../rules/controls/", import.meta.url);
const partsOf = (part) => [part, ...(part.parts ?? []).flatMap(partsOf)];

test("the text of a password field is hidden in every look that draws one", () => {
  const found = {};
  for (const name of readdirSync(folder).filter((one) => one.endsWith(".v1.json") && !one.startsWith("bindings"))) {
    const field = JSON.parse(readFileSync(new URL(name, folder), "utf8")).controls["password-field"];
    if (field) found[name.replace(".v1.json", "")] = partsOf(field.root).filter(({ slot }) => slot === "text").map(({ style, when = [] }) => style?.textMask ?? when.find(({ if: names }) => names[0] === "!styled:textMask")?.style.textMask);
  }
  assert.ok(Object.keys(found).length > 5);
  for (const [look, masks] of Object.entries(found)) for (const mask of masks) assert.match(mask ?? "", /^(disc|"●")$/, look);
});

test("a GTK password field has its eye only when the app asks for it", () => {
  const plain = (given) => controlTree({ platform: "gtk", type: "GtkPasswordEntry", location: { file: "app", line: 1, column: 1 }, arguments: { text: "abc", ...given } }, () => ({})).control.numbers;
  assert.deepEqual([plain({}), plain({ "show-peek-icon": false }), plain({ "show-peek-icon": true })], [{ plain: 1 }, { plain: 1 }, undefined]);
});

const read = (platform, type, given, environment) => {
  const { children = [], style = [] } = controlTree({ platform, type, location: { file: "app", line: 1, column: 1 }, arguments: given, environment }, () => ({}));
  return [children[0]?.parts[0].value, style.findLast(({ property }) => property === "textMask")?.value.value];
};

test("the last letter shows for a moment where the system or the app says so", () => {
  const compose = (given, environment) => read("compose", "SecureTextField", { text: "abc", ...given }, environment);
  const just = { millisecondsSinceLastKey: 200 };
  assert.deepEqual(compose({}, just), ["••c", "none"]);
  assert.deepEqual(compose({}, { millisecondsSinceLastKey: 1500 }), ["abc", undefined]);
  assert.deepEqual(compose({}, { ...just, TEXT_SHOW_PASSWORD: 0 }), ["abc", undefined]);
  assert.deepEqual(compose({ textObfuscationMode: "TextObfuscationMode.RevealLastTyped" }, { ...just, TEXT_SHOW_PASSWORD: 0 }), ["••c", "none"]);
  assert.deepEqual(compose({ textObfuscationMode: "TextObfuscationMode.Hidden" }, just), ["abc", undefined]);
  const gtk = (timeout) => read("gtk", "GtkPasswordEntry", { text: "abc" }, { ...just, "gtk-entry-password-hint-timeout": timeout });
  assert.deepEqual([gtk(600), gtk(0)], [["●●c", "none"], ["abc", undefined]]);
});

test("the app chooses the sign, or shows the password", () => {
  const compose = (type, given) => read("compose", type, { text: "abc", ...given });
  const [star, open] = [{ textObfuscationCharacter: "*" }, { textObfuscationMode: "TextObfuscationMode.Visible" }];
  assert.deepEqual(compose("SecureTextField", star), ["abc", '"*"']);
  assert.deepEqual(compose("SecureTextField", { ...star, ...open }), ["abc", "none"]);
  const flutter = (given) => read("flutter", "material.TextField", { controller: { type: "TextEditingController", arguments: { text: "abc" } }, ...given })[1];
  assert.deepEqual([flutter({ obscureText: true }), flutter({ obscureText: true, obscuringCharacter: "*" }), flutter({ obscuringCharacter: "*" })], ["disc", '"*"', undefined]);
  assert.deepEqual([compose("BasicSecureTextField", star)[0], compose("BasicSecureTextField", open)[0]], ["***", "abc"]);
});
