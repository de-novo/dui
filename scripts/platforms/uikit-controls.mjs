// Builds the UIKit reference host (scripts/platforms/uikit-host) as a Mac Catalyst app with
// the iPad idiom, runs it without a simulator, and records what it measures in
// rules/controls/measured/uikit.v1.json. Opt-in: it needs a Mac with Xcode and the Mac
// Catalyst SDK. The pictures stay in target/uikit-host/pictures.
//
//   node scripts/platforms/uikit-controls.mjs            measure and compare with the file
//   node scripts/platforms/uikit-controls.mjs --write    measure and record
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { compact, record, swiftSources } from "./appkit-controls.mjs";

const root = new URL("../../", import.meta.url);
const path = (relative) => fileURLToPath(new URL(relative, root));
const OUTPUT = path("rules/controls/measured/uikit.v1.json");
const HOST = path("scripts/platforms/uikit-host/");
const TARGET = path("target/uikit-host/");
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28 });

/// Builds sources as a Mac Catalyst app of this name and returns its executable.
export function build(name, sources) {
  const bundle = `${TARGET}${name}.app`;
  mkdirSync(`${bundle}/Contents/MacOS`, { recursive: true });
  copyFileSync(HOST + "Info.plist", `${bundle}/Contents/Info.plist`);
  const sdk = run("xcrun", ["--sdk", "macosx", "--show-sdk-path"]).trim();
  const executable = `${bundle}/Contents/MacOS/uikit-host`;
  run("xcrun", [
    "--sdk", "macosx", "swiftc", "-O", "-target", "arm64-apple-ios26.0-macabi",
    "-Fsystem", `${sdk}/System/iOSSupport/System/Library/Frameworks`,
    ...sources, "-o", executable,
  ]);
  run("codesign", ["--sign", "-", "--force", bundle]);
  return executable;
}

/// How much wider UIKit sets each letter of the system font than the Mac does, by font size.
export function spacing() {
  const text = path("scripts/platforms/uikit-spacing.swift");
  mkdirSync(TARGET, { recursive: true });
  run("xcrun", ["--sdk", "macosx", "swiftc", text, "-o", `${TARGET}spacing`]);
  const [mac, phone] = [`${TARGET}spacing`, build("spacing", [text])].map((one) => JSON.parse(run(one, [])));
  const wider = Object.entries(phone).map(([size, width]) => [size, Math.round((width - mac[size]) * 1e4) / 1e4]);
  return Object.fromEntries(wider.filter(([, by]) => by !== 0));
}

function measure() {
  process.stderr.write(run(build("uikit-host", swiftSources(HOST)), [TARGET, "--scales", "1,2"]));
  const facts = JSON.parse(readFileSync(TARGET + "facts.json", "utf8"));
  const cases = Object.entries(facts.cases).map(([id, value]) => ({ id, ...value }));
  return { ...facts, system: { ...facts.system, spacing: spacing() }, cases };
}

/// The versions of the tools that a host was built with.
export function toolchain() {
  const sdk = run("xcrun", ["--sdk", "macosx", "--show-sdk-version"]).trim();
  const xcode = run("xcodebuild", ["-version"]).trim().split("\n").join(" ");
  return `${xcode}, macOS SDK ${sdk}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const facts = measure();
  const document = {
    schemaVersion: 1,
    source: `Measured by scripts/platforms/uikit-host under Mac Catalyst with the iPad idiom, ${toolchain()}`,
    system: facts.system,
    colors: facts.colors,
    cases: compact(facts),
  };
  record("uikit", OUTPUT, document);
}
