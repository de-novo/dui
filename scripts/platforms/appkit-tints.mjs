// Records how the colors of the AppKit look change in an app with an accent color of its own, in
// rules/controls/measured/appkit-tints.v1.json: the AppKit host draws its cases as an app whose
// `NSAccentColorName` names a color of its asset catalog, and the look is built from those
// pictures. No setting of the user is read or changed. Every case is drawn with the first color.
// The colors that are more than the accent laid over another color are drawn with several more.
//
//   node scripts/platforms/appkit-tints.mjs            measure and compare with the file
//   node scripts/platforms/appkit-tints.mjs --write    measure and record
//   … --host APPKIT-HOST                               with a host that is built already
//   … --reuse                                          with the first color as it was drawn last
//
// The pictures of the first color stay in target/appkit-host-seeded, where
// compare-platform-pictures.mjs --host appkit --seed #2e7d32 reads them.
import { execFile, execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { buildHost, compact, joined, record } from "./appkit-controls.mjs";
import { table } from "./appkit-look.mjs";
import { changed } from "../../target/look-tools/look-facts.cjs";
import { toolchain } from "./uikit-controls.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const TARGET = path("target/appkit-host-seeded/");
const FIRST = "#2e7d32";
/// None is so dark or so light that the words of a chosen row vanish in one of the schemes.
const MORE = ["#808080", "#00c7be", "#ff0000", "#00ff00", "#0000ff", "#808000", "#ff9500", "#ffcc00"];
/// The cases with a color that no mix of the accent and one other color gives.
const SOME = ["table.source-list-chosen", "list.sidebar-one", "page-sidebar", "progress-ring.determinate", "navigation-bar-prominent", "button.tinted"];
/// The cases with words or a mark on the accent, which turn dark on a bright one, and two accents
/// on either side of that.
const INKED = ["button.default", "toggle-button", "checkbox", "radio-button", "segmented-control"];
const INKED_IN = ["#ff9500", "#ffcc00"];
/// The kinds that open a window, which a bundled host must not, and text, which AppKit does not
/// draw in a transparent window. The actions of a swiped row do not follow the accent, and AppKit
/// opens them too late on a busy machine. All of these keep the colors of the usual run.
const LEFT_OUT = ["menu", "popover", "suggestion-list", "alert-dialog", "font-picker", "status-item", "text-area", "swipe-actions"];
const PARTS = 4;
const start = promisify(execFile);
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28 });

const PLIST = `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.dui.appkit-host</string>
<key>CFBundleExecutable</key><string>appkit-host</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSAccentColorName</key><string>Accent</string>
<key>LSUIElement</key><true/>
</dict></plist>
`;

/// The host as an app with this accent color; returns its executable.
function bundle(host, tint) {
  const contents = `${TARGET}appkit-host.app/Contents`;
  const catalog = `${TARGET}Colors.xcassets`;
  for (const folder of [`${contents}/MacOS`, `${contents}/Resources`, `${catalog}/Accent.colorset`]) mkdirSync(folder, { recursive: true });
  const [red, green, blue] = [1, 3, 5].map((at) => `0x${tint.slice(at, at + 2)}`);
  const info = { author: "xcode", version: 1 };
  writeFileSync(`${catalog}/Contents.json`, JSON.stringify({ info }));
  writeFileSync(`${catalog}/Accent.colorset/Contents.json`, JSON.stringify({ info, colors: [{ idiom: "universal", color: { "color-space": "srgb", components: { red, green, blue, alpha: "1.000" } } }] }));
  run("xcrun", ["actool", catalog, "--compile", `${contents}/Resources`, "--platform", "macosx", "--minimum-deployment-target", "26.0"]);
  writeFileSync(`${contents}/Info.plist`, PLIST);
  const executable = `${contents}/MacOS/appkit-host`;
  copyFileSync(host, executable);
  run("codesign", ["--sign", "-", "--force", `${TARGET}appkit-host.app`]);
  return executable;
}

/// The facts of the cases drawn with an accent color, in the form of the measured file.
async function drawn(host, tint, only) {
  const target = tint === FIRST ? TARGET : `${TARGET}${tint.slice(1)}/`;
  if (!only && process.argv.includes("--reuse")) return JSON.parse(readFileSync(`${target}measured.v1.json`, "utf8"));
  mkdirSync(target, { recursive: true });
  const executable = bundle(host, tint);
  const parts = Array.from({ length: PARTS }, async (_, index) => {
    await start(executable, [target, "--scales", "2", "--skip", LEFT_OUT.join(","), "--part", `${index}/${PARTS}`, ...(only ? ["--only", only.join(",")] : [])], { maxBuffer: 1 << 28 });
    return JSON.parse(readFileSync(`${target}facts-${index}.json`, "utf8"));
  });
  const facts = joined(await Promise.all(parts));
  const found = { colors: facts.colors, cases: compact(facts) };
  if (!only) writeFileSync(`${target}measured.v1.json`, JSON.stringify({ ...facts, cases: found.cases }));
  return found;
}

const host = option("--host") ?? buildHost();
const measured = JSON.parse(readFileSync(path("rules/controls/measured/appkit.v1.json"), "utf8"));
const usual = table(measured).colors;
const cases = {};
for (const [tint, only] of [[FIRST], ...MORE.map((one) => [one, INKED_IN.includes(one) ? [...SOME, ...INKED] : SOME])]) {
  const own = await drawn(host, tint, only);
  cases[tint] = changed(usual, table({ ...measured, colors: own.colors, cases: { ...measured.cases, ...own.cases } }).colors, 2);
}
record("appkit tints", path("rules/controls/measured/appkit-tints.v1.json"), {
  schemaVersion: 1,
  source: `Measured by scripts/platforms/appkit-tints.mjs with ${toolchain()}`,
  cases,
});

function option(name) {
  return process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : undefined;
}
