// Builds the UIKit reference host (scripts/platforms/uikit-host) as a Mac Catalyst app with
// the iPad idiom, runs it without a simulator, and records what it measures in
// rules/controls/measured/uikit.v1.json. Opt-in: it needs a Mac with Xcode and the Mac
// Catalyst SDK. The pictures stay in target/uikit-host/pictures.
//
//   node scripts/platforms/uikit-controls.mjs            measure and compare with the file
//   node scripts/platforms/uikit-controls.mjs --write    measure and record
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { compact, format } from "./appkit-controls.mjs";

const root = new URL("../../", import.meta.url);
const path = (relative) => fileURLToPath(new URL(relative, root));
const OUTPUT = path("rules/controls/measured/uikit.v1.json");
const HOST = path("scripts/platforms/uikit-host/");
const TARGET = path("target/uikit-host/");
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28 });

function measure() {
  const bundle = TARGET + "uikit-host.app/Contents/";
  mkdirSync(bundle + "MacOS", { recursive: true });
  copyFileSync(HOST + "Info.plist", bundle + "Info.plist");
  const sdk = run("xcrun", ["--sdk", "macosx", "--show-sdk-path"]).trim();
  const sources = readdirSync(HOST).filter((name) => name.endsWith(".swift")).map((name) => HOST + name);
  run("xcrun", [
    "--sdk", "macosx", "swiftc", "-O", "-target", "arm64-apple-ios26.0-macabi",
    "-Fsystem", `${sdk}/System/iOSSupport/System/Library/Frameworks`,
    ...sources, "-o", bundle + "MacOS/uikit-host",
  ]);
  run("codesign", ["--sign", "-", "--force", TARGET + "uikit-host.app"]);
  process.stderr.write(run(bundle + "MacOS/uikit-host", [TARGET, "--scales", "1,2"]));
  const facts = JSON.parse(readFileSync(TARGET + "facts.json", "utf8"));
  const cases = Object.entries(facts.cases).map(([id, value]) => ({ id, ...value }));
  return { ...facts, cases };
}

function source() {
  const sdk = run("xcrun", ["--sdk", "macosx", "--show-sdk-version"]).trim();
  const xcode = run("xcodebuild", ["-version"]).trim().split("\n").join(" ");
  return `Measured by scripts/platforms/uikit-host under Mac Catalyst with the iPad idiom, ${xcode}, macOS SDK ${sdk}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const facts = measure();
  const document = {
    schemaVersion: 1,
    source: source(),
    system: facts.system,
    colors: facts.colors,
    cases: compact(facts),
  };
  const text = format(document);
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log(`wrote ${Object.keys(document.cases).length} cases`);
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(same ? "uikit controls: same as recorded" : "uikit controls: differ from the recorded file");
    process.exitCode = same ? 0 : 1;
  }
}
