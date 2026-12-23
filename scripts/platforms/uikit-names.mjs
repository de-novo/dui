// Compares what rules/input/content.v1.json says the names of UIKit show with UIKit itself:
// the system tab items, the search tab and the accessories of a list cell. It needs a Mac
// with Xcode. The host runs under Mac Catalyst in English. Usage: node uikit-names.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (name) => fileURLToPath(new URL("../../" + name, import.meta.url));
const run = (command, args) => execFileSync(command, args, { encoding: "utf8" });
const bundle = path("target/uikit-names/uikit-host.app/Contents/");

function measured() {
  mkdirSync(bundle + "MacOS", { recursive: true });
  copyFileSync(path("scripts/platforms/uikit-host/Info.plist"), bundle + "Info.plist");
  const sdk = run("xcrun", ["--sdk", "macosx", "--show-sdk-path"]).trim();
  const frameworks = ["-Fsystem", `${sdk}/System/iOSSupport/System/Library/Frameworks`];
  const program = bundle + "MacOS/uikit-host";
  run("xcrun", ["--sdk", "macosx", "swiftc", "-target", "arm64-apple-ios26.0-macabi", ...frameworks, path("scripts/platforms/uikit-names.swift"), "-o", program]);
  run("codesign", ["--sign", "-", "--force", path("target/uikit-names/uikit-host.app")]);
  return JSON.parse(run(program, ["-AppleLanguages", "(en)"]));
}

const { entries, types } = JSON.parse(readFileSync(path("rules/input/content.v1.json"), "utf8")).platforms.ios;
const symbolOf = (item) => item?.arguments?.systemName;
const CHEVRON = "chevron.forward";

// The content of the tables in the words of the host. The look draws the chevron of a row.
const ofEntry = ({ label, icon, trailing, numbers }) => ({
  ...(label ? { label } : {}),
  symbols: [symbolOf(icon), symbolOf(trailing), numbers?.chevron && CHEVRON].filter(Boolean),
});
const all = (table) => Object.fromEntries(Object.entries(table).map(([name, entry]) => [name, ofEntry(entry)]));
const { label, icon } = types["UIKit.UISearchTab"].$content;
const shown = measured();
const accessory = (name) => ({ symbols: types[`UIKit.UICellAccessory.${name}`].$content.content.map(symbolOf) });

assert.deepEqual(all(entries.tabBarItem), shown.tabBarItem);
assert.deepEqual({ label: label[0], symbols: icon.map(symbolOf) }, shown.searchTab.search);
assert.deepEqual(all(entries.cellAccessory), shown.cellAccessory);
for (const [name, entry] of Object.entries(shown.UICellAccessory)) assert.deepEqual(accessory(name), entry, name);
console.log("the names of UIKit show what the tables say");
